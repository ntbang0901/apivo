//! Viết ra chữ cho người đọc.

use std::{
    fmt::Write as _,
    io::{self, Write as _},
};

use anyhow::Result;
use serde_json::Value;
use time::{OffsetDateTime, UtcOffset, macros::format_description};

use crate::{output::print, text::clean};

#[derive(Clone, Copy)]
pub struct Time(pub UtcOffset);

impl Time {
    pub fn at(self, millis: i64) -> String {
        let format = format_description!("[year]-[month]-[day] [hour]:[minute]:[second]");
        OffsetDateTime::from_unix_timestamp_nanos(i128::from(millis) * 1_000_000)
            .ok()
            .and_then(|at| at.to_offset(self.0).format(format).ok())
            .unwrap_or_default()
    }

    /// Ô trống của JSON thành một gạch.
    pub fn of(self, value: &Value) -> String {
        value.as_i64().map_or_else(|| "-".into(), |at| self.at(at))
    }
}

/// Ra stderr, để không lẫn vào dữ liệu mà script đọc.
pub fn said(text: &str) {
    let _ = writeln!(io::stderr(), "{text}");
}

pub fn line(text: &str) -> Result<()> {
    print(format!("{text}\n").as_bytes())
}

pub fn json(value: &Value) -> Result<()> {
    print(format!("{value:#}\n").as_bytes())
}

pub fn text(value: &Value) -> String {
    clean(value.as_str().unwrap_or_default()).into_owned()
}

pub fn outcome(value: &Value) -> &'static str {
    match value.as_str().unwrap_or_default() {
        "passed" => "đạt",
        "failed" => "test hỏng",
        "error" => "lỗi",
        "timedOut" => "hết giờ",
        "blocked" => "không chạy được",
        "stopped" => "bị dừng",
        "missed" => "lỡ lịch",
        "offline" => "mất mạng",
        "slept" => "máy ngủ giữa chừng",
        _ => "-",
    }
}

pub fn health(value: &Value) -> &'static str {
    match value.as_str().unwrap_or_default() {
        "healthy" => "đạt",
        "unhealthy" => "đang hỏng",
        _ => "chưa rõ",
    }
}

pub fn state(monitor: &Value) -> &'static str {
    if !monitor["removedAt"].is_null() {
        "đã xóa"
    } else if monitor["enabled"] == true {
        "đang bật"
    } else {
        "tạm dừng"
    }
}

pub fn schedule(value: &Value) -> String {
    let cron = text(&value["cron"]);
    if cron.is_empty() {
        return "chỉ khi được gọi".into();
    }
    match text(&value["timezone"]) {
        zone if zone.is_empty() => cron,
        zone => format!("{cron} ({zone})"),
    }
}

pub fn millis(value: &Value) -> String {
    value.as_u64().map_or_else(
        || "-".into(),
        |millis| crate::text::time(std::time::Duration::from_millis(millis)),
    )
}

/// Dài hơn thì một cái tên đẩy mọi cột sau nó ra khỏi màn hình. `--json` vẫn có đủ chữ.
const WIDEST: usize = 48;

/// Một ô nằm gọn trên một dòng của nó. Cột cuối được dài bao nhiêu cũng được.
fn one_line(cell: &str, is_last: bool) -> String {
    let cell = cell.replace(['\n', '\r', '\t'], " ");
    match cell.char_indices().nth(WIDEST - 1) {
        Some((at, last)) if !is_last && at + last.len_utf8() < cell.len() => {
            format!("{}…", &cell[..at])
        }
        _ => cell,
    }
}

/// Cột cuối không được đệm, nên dòng nào cũng không thừa khoảng trắng.
pub fn table(rows: &[Vec<String>]) -> String {
    let rows: Vec<Vec<String>> = rows
        .iter()
        .map(|row| {
            let cells = row.iter().enumerate();
            cells
                .map(|(at, cell)| one_line(cell, at + 1 == row.len()))
                .collect()
        })
        .collect();
    let mut widths: Vec<usize> = vec![];
    for row in &rows {
        widths.resize(widths.len().max(row.len()), 0);
        for (width, cell) in widths.iter_mut().zip(row) {
            *width = (*width).max(cell.chars().count());
        }
    }
    let mut out = String::new();
    for row in &rows {
        let mut line = String::new();
        for (cell, width) in row.iter().zip(&widths) {
            let _ = write!(line, "{cell:width$}  ");
        }
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_name_or_a_line_break_in_it_does_not_break_the_table() {
        let row = |name: &str, last: &str| vec![name.to_owned(), last.to_owned()];
        let long = "đ".repeat(300);
        let shown = table(&[
            row("TÊN", "ID"),
            row(&long, &long),
            row("a\nb\tc", "2"),
            row(&"đ".repeat(48), "3"),
        ]);
        let lines: Vec<&str> = shown.lines().collect();
        assert_eq!(lines.len(), 4, "{shown}");
        assert_eq!(lines[1], format!("{}…  {long}", "đ".repeat(47)));
        assert_eq!(lines[2], format!("a b c{}2", " ".repeat(45)));
        assert_eq!(lines[3], format!("{}  3", "đ".repeat(48)));
    }
}
