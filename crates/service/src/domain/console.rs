//! Console: mọi thứ script in ra, mọi lượt đi ra mạng, mọi lời nhắc của engine.

use std::{collections::VecDeque, path::PathBuf, sync::Mutex};

use s1post_local::now;
use s1post_runner::{ItemInfo, Source};
use s1post_script::LogLevel;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::request::{
    Failure,
    report::{HopView, ScriptProblem, TestView},
};
use crate::{
    ApiError, AppEvent,
    ctx::Ctx,
    route::{Nothing, Route},
    space::lock,
};

/// Số dòng được giữ. Dòng cũ hơn bị bỏ để app chạy cả ngày không phình bộ nhớ.
pub(crate) const KEEP: usize = 5000;
/// Số byte của mọi dòng cộng lại. Một dòng mang phần đầu của body nên có khi nặng cả trăm KB, và giao
/// diện giữ một bản nữa.
const BUDGET: usize = 24 * 1024 * 1024;

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("console.list", list),
        Route::new("console.clear", clear),
        Route::new("console.save", save),
    ]
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ConsoleEntry {
    pub id: u64,
    pub at: i64,
    /// Lần gửi hoặc lần chạy sinh ra dòng này.
    pub send: String,
    pub item: Option<String>,
    pub name: Option<String>,
    pub body: ConsoleBody,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ConsoleBody {
    Log {
        level: Level,
        values: Vec<Value>,
        /// `values` sau khi che bí mật. `null` khi không có gì phải che.
        masked: Option<Vec<Value>>,
    },
    Warning {
        text: String,
    },
    /// Câu script hỏi một dataset.
    Query {
        dataset: String,
        source: Option<String>,
        sql: String,
        /// `null` khi câu hỏng.
        rows: Option<u32>,
        /// Mili giây.
        elapsed: u32,
        error: Option<String>,
    },
    /// Một lượt gọi thật tới kho ngoài. Không có body hay header, vì chúng chứa token.
    Keystore {
        /// Tên kết nối.
        store: String,
        /// Mục trong két đang cần.
        item: Option<String>,
        what: String,
        status: Option<u16>,
        /// Mili giây.
        elapsed: u32,
        error: Option<String>,
    },
    ScriptError {
        problem: ScriptProblem,
    },
    TestFailed {
        test: TestView,
    },
    Traffic {
        source: TrafficSource,
        hops: Vec<HopView>,
        error: Option<Failure>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Level {
    Log,
    Info,
    Warn,
    Error,
    Debug,
}

impl From<LogLevel> for Level {
    fn from(level: LogLevel) -> Self {
        match level {
            LogLevel::Log => Self::Log,
            LogLevel::Info => Self::Info,
            LogLevel::Warn => Self::Warn,
            LogLevel::Error => Self::Error,
            LogLevel::Debug => Self::Debug,
        }
    }
}

/// Ai gây ra lượt gửi.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum TrafficSource {
    /// Chính request.
    Request,
    /// Lượt hỏi đường mà Digest và NTLM cần trước khi đăng nhập được.
    Login,
    /// `pm.sendRequest`.
    Script,
    /// `pm.execution.runRequest`.
    Nested,
    /// Bước lấy hoặc làm mới token.
    Token,
}

impl TrafficSource {
    /// Thuộc về chính request, không phải do script gửi thêm.
    pub fn is_own(self) -> bool {
        matches!(self, Self::Request | Self::Login)
    }
}

impl From<Source> for TrafficSource {
    fn from(source: Source) -> Self {
        match source {
            Source::Request => Self::Request,
            Source::Login => Self::Login,
            Source::Script => Self::Script,
            Source::Nested => Self::Nested,
            Source::Token => Self::Token,
        }
    }
}

/// Các dòng gần đây của mọi workspace đang mở.
#[derive(Default)]
pub(crate) struct Console(Mutex<Lines>);

#[derive(Default)]
struct Lines {
    next: u64,
    list: VecDeque<Line>,
    /// Tổng `weight` của `list`.
    weight: usize,
}

struct Line {
    /// ID của workspace.
    space: String,
    entry: ConsoleEntry,
    weight: usize,
}

impl Lines {
    fn push(&mut self, space: String, entry: ConsoleEntry) {
        let weight = weigh(&entry.body);
        self.weight += weight;
        self.list.push_back(Line {
            space,
            entry,
            weight,
        });
        self.trim();
    }

    /// Dòng đã đổi, `None` khi nó đã bị bỏ hoặc không có gì khác.
    fn replace(&mut self, id: u64, body: ConsoleBody) -> Option<ConsoleEntry> {
        let place = self
            .list
            .binary_search_by_key(&id, |line| line.entry.id)
            .ok()?;
        let line = &mut self.list[place];
        if line.entry.body == body {
            return None;
        }
        let weight = weigh(&body);
        self.weight = self.weight - line.weight + weight;
        line.weight = weight;
        line.entry.body = body;
        Some(line.entry.clone())
    }

    /// Bỏ mọi dòng của một workspace.
    fn forget(&mut self, space: &str) {
        self.list.retain(|line| line.space != space);
        self.weight = self.list.iter().map(|line| line.weight).sum();
    }

    fn trim(&mut self) {
        while self.list.len() > KEEP || self.weight > BUDGET && self.list.len() > 1 {
            let oldest = self.list.pop_front();
            self.weight -= oldest.map_or(0, |line| line.weight);
        }
    }
}

/// Cỡ của dòng khi viết ra, gần với chỗ nó chiếm trong bộ nhớ.
fn weigh(body: &ConsoleBody) -> usize {
    struct Count(usize);
    impl std::io::Write for Count {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0 += bytes.len();
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut count = Count(0);
    // Bộ đếm không bao giờ từ chối, còn dòng nào cũng viết được vì nó vốn được gửi cho giao diện.
    let _ = serde_json::to_writer(&mut count, body);
    count.0
}

impl Console {
    /// Trả về ID của dòng vừa ghi.
    pub fn write(
        &self,
        ctx: &Ctx,
        send: &str,
        item: Option<&ItemInfo>,
        body: ConsoleBody,
    ) -> Option<u64> {
        let space = ctx.space.as_ref()?;
        let entry = {
            let mut lines = lock(&self.0);
            lines.next += 1;
            let entry = ConsoleEntry {
                id: lines.next,
                at: now(),
                send: send.to_owned(),
                item: item.map(|item| item.id.clone()),
                name: item.map(|item| item.name.clone()),
                body,
            };
            lines.push(space.id.clone(), entry.clone());
            entry
        };
        let id = entry.id;
        ctx.emit(AppEvent::Console {
            entries: vec![entry],
        });
        Some(id)
    }

    /// Thay nội dung của các dòng đã ghi. `bodies` xếp theo ID tăng dần; dòng đã bị bỏ thì thôi.
    pub fn rewrite(&self, ctx: &Ctx, bodies: Vec<(u64, ConsoleBody)>) {
        let mut entries = vec![];
        {
            let mut lines = lock(&self.0);
            for (id, body) in bodies {
                entries.extend(lines.replace(id, body));
            }
            lines.trim();
        }
        if !entries.is_empty() {
            ctx.emit(AppEvent::Console { entries });
        }
    }
}

async fn list(ctx: Ctx, _: Nothing) -> Result<Vec<ConsoleEntry>, ApiError> {
    let id = &ctx.space()?.id;
    let lines = lock(&ctx.app.console().0);
    let mine = lines.list.iter().filter(|line| line.space == *id);
    Ok(mine.map(|line| line.entry.clone()).collect())
}

async fn clear(ctx: Ctx, _: Nothing) -> Result<(), ApiError> {
    let id = &ctx.space()?.id;
    lock(&ctx.app.console().0).forget(id);
    Ok(())
}

#[derive(Deserialize, TS)]
struct SaveConsole {
    path: PathBuf,
    /// Các dòng đang hiện, ở dạng chữ.
    text: String,
}

async fn save(_: Ctx, params: SaveConsole) -> Result<(), ApiError> {
    let SaveConsole { path, text } = params;
    tokio::fs::write(&path, text)
        .await
        .map_err(|error| ApiError::refused(format!("không ghi được {}: {error}", path.display())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(id: u64, text: usize) -> ConsoleEntry {
        let text = "a".repeat(text);
        ConsoleEntry {
            id,
            at: 0,
            send: String::new(),
            item: None,
            name: None,
            body: ConsoleBody::Warning { text },
        }
    }

    fn ids(lines: &Lines) -> Vec<u64> {
        lines.list.iter().map(|line| line.entry.id).collect()
    }

    #[test]
    fn heavy_lines_push_the_oldest_ones_out_before_the_count_is_reached() {
        let mut lines = Lines::default();
        for id in 1..=100 {
            lines.push("w".into(), line(id, 1024 * 1024));
        }
        let kept = ids(&lines);
        assert!(kept.len() < BUDGET / (1024 * 1024) + 1, "{}", kept.len());
        assert_eq!(kept.last(), Some(&100));
        assert!(lines.weight <= BUDGET);
    }

    #[test]
    fn the_newest_line_stays_even_when_it_alone_is_too_heavy() {
        let mut lines = Lines::default();
        lines.push("w".into(), line(1, 10));
        lines.push("w".into(), line(2, BUDGET * 2));
        assert_eq!(ids(&lines), [2]);
    }

    #[test]
    fn a_line_that_grows_when_rewritten_is_weighed_again() {
        let mut lines = Lines::default();
        lines.push("w".into(), line(1, 10));
        let before = lines.weight;
        let text = "a".repeat(1000);
        assert!(lines.replace(1, ConsoleBody::Warning { text }).is_some());
        assert!(lines.weight >= before + 900, "{} {before}", lines.weight);
        lines.forget("other");
        assert!(lines.weight > 0);
        lines.forget("w");
        assert_eq!(lines.weight, 0);
    }
}
