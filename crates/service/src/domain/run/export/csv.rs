//! Bảng mở được bằng Excel, mỗi request trong mỗi vòng là một dòng.

use std::io::Write;

use super::{Source, Written, iso};
use crate::domain::run::result::RowOutcome;

const COLUMNS: &str = "Iteration,Location,Request,Method,URL,Result,Status,Time (ms),Size (bytes),\
    Tests passed,Total tests,Attempts,Error,Sent at";

pub(super) fn write(source: &Source<'_>, out: &mut impl Write) -> Written {
    // Thiếu dấu này thì Excel đọc tiếng Việt thành ký tự lạ.
    out.write_all("\u{feff}".as_bytes())?;
    write!(out, "{COLUMNS}\r\n")?;
    source.each(|one| {
        let row = &one.row;
        let url = one.detail.report.hops.first().map(|hop| hop.url.as_str());
        let cells = [
            (row.iteration + 1).to_string(),
            cell(&one.info.path.join(" / ")),
            cell(&one.info.name),
            cell(&one.info.method),
            cell(url.unwrap_or_default()),
            outcome(row.outcome).to_owned(),
            row.status
                .map_or_else(String::new, |status| status.to_string()),
            format!("{:.1}", row.elapsed),
            row.size.to_string(),
            row.passed.to_string(),
            row.tests.to_string(),
            row.attempt.to_string(),
            cell(row.problem.as_deref().unwrap_or_default()),
            iso(one.detail.report.at),
        ];
        write!(out, "{}\r\n", cells.join(","))?;
        Ok(())
    })
}

fn outcome(outcome: RowOutcome) -> &'static str {
    match outcome {
        RowOutcome::Passed => "passed",
        RowOutcome::Failed => "failed",
        RowOutcome::Error => "send error",
        RowOutcome::Skipped => "skipped",
    }
}

/// Tên và câu lỗi đến từ collection hay server. Bắt đầu bằng các ký tự này thì Excel coi là công
/// thức và chạy nó.
fn cell(text: &str) -> String {
    let runs = text.starts_with(['=', '+', '-', '@', '\t', '\r']);
    let text = if runs {
        format!("'{text}")
    } else {
        text.to_owned()
    };
    if text.contains(['"', ',', '\n', '\r']) {
        return format!("\"{}\"", text.replace('"', "\"\""));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_is_never_a_formula() {
        for (text, expected) in [
            ("Đơn hàng", "Đơn hàng"),
            ("=1+1", "'=1+1"),
            ("@SUM(A1)", "'@SUM(A1)"),
            ("a, \"b\"\nc", "\"a, \"\"b\"\"\nc\""),
            ("", ""),
        ] {
            assert_eq!(cell(text), expected);
        }
    }
}
