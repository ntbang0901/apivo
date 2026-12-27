//! In kết quả: chữ cho người đọc, hoặc JSON cho chương trình.

use std::{
    env,
    io::{self, IsTerminal},
};

use anyhow::Result;
use serde_json::Value;

use crate::{
    args::{Color, Common},
    ask::{Answer, line},
    fail::Fail,
    output::print,
    text::clean,
};

pub struct Out {
    pub json: bool,
    pub silent: bool,
    pub color: bool,
    yes: bool,
}

impl Out {
    pub fn new(common: &Common) -> Self {
        Self {
            json: common.json,
            silent: common.silent,
            color: colored(common.color),
            yes: common.yes,
        }
    }

    pub fn emit(&self, json: &Value, human: impl FnOnce() -> String) -> Result<()> {
        if self.silent {
            return Ok(());
        }
        let text = if self.json {
            format!("{json:#}\n")
        } else {
            let text = human();
            match text.is_empty() || text.ends_with('\n') {
                true => text,
                false => text + "\n",
            }
        };
        print(text.as_bytes())
    }

    /// Điều người dùng nên biết nhưng không phải kết quả.
    pub fn note(&self, text: &str) {
        if !self.silent {
            crate::note(text);
        }
    }

    /// Hỏi trước khi làm điều khó lấy lại. Không có ai để hỏi thì cần `--yes`.
    pub async fn confirm(&self, question: &str) -> Result<()> {
        if self.yes {
            return Ok(());
        }
        let answer = match io::stdin().is_terminal() {
            true => line(&format!("{} [c/K] ", clean(question))).await,
            false => Answer::Nobody,
        };
        match answer {
            Answer::Typed(text) if ["c", "có", "y", "yes"].contains(&text.trim()) => Ok(()),
            Answer::Typed(_) | Answer::Cancelled => {
                Err(Fail::refused("đã thôi, chưa làm gì").into())
            }
            Answer::Nobody => Err(Fail::usage(format!(
                "{question}\nKhông có terminal để hỏi, thêm --yes nếu chắc chắn"
            ))
            .into()),
        }
    }
}

/// File và ống thì không tô, trừ khi được bảo.
fn colored(asked: Option<Color>) -> bool {
    let set = |name: &str| env::var_os(name).unwrap_or_default();
    match asked {
        Some(Color::On) => true,
        Some(Color::Off) => false,
        Some(Color::Auto) | None => {
            io::stdout().is_terminal() && set("NO_COLOR").is_empty() && set("TERM") != "dumb"
        }
    }
}

/// Các cột thẳng hàng, cột cuối không chèn thêm khoảng trắng.
pub fn table(rows: &[Vec<String>]) -> String {
    let rows: Vec<Vec<String>> = rows
        .iter()
        .map(|row| row.iter().map(|cell| clean(cell).into_owned()).collect())
        .collect();
    let columns = rows.iter().map(Vec::len).max().unwrap_or_default();
    let widths: Vec<usize> = (0..columns)
        .map(|at| {
            let cells = rows.iter().filter_map(|row| row.get(at));
            cells
                .map(|cell| cell.chars().count())
                .max()
                .unwrap_or_default()
        })
        .collect();
    let lines = rows.iter().map(|row| {
        let cells = row.iter().zip(&widths);
        let cells = cells.map(|(cell, width)| format!("{cell:width$}"));
        cells.collect::<Vec<_>>().join("  ").trim_end().to_owned() + "\n"
    });
    lines.collect()
}
