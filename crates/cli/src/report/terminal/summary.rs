//! Phần tổng kết in sau khi chạy xong.

use std::{path::PathBuf, time::Duration};

use s1post_runner::RunEnd;

use super::{Terminal, indented};
use crate::{
    ledger::Results,
    report::RunRecord,
    text::{Tone, size, time},
};

impl Terminal {
    /// `end` là `None` khi người dùng dừng giữa chừng.
    pub fn summary(&self, results: &Results, end: Option<RunEnd>, elapsed: Duration) {
        if !self.trim.no_summary {
            self.numbers(results, end, elapsed);
        }
        if !self.trim.no_failures {
            self.failures(results);
        }
    }

    fn numbers(&self, results: &Results, end: Option<RunEnd>, elapsed: Duration) {
        let stats = &results.stats;
        let passed = results.failures.is_empty() && end == Some(RunEnd::Completed);
        let verdict = match (passed, stats.previews) {
            (true, 0) => self.style.paint(Tone::Good, "ĐẠT"),
            (true, _) => self.style.paint(Tone::Strong, "CHƯA GỬI GÌ"),
            (false, _) => self.style.paint(Tone::Bad, "HỎNG"),
        };
        let mut head = vec![
            verdict,
            format!("{} vòng", stats.iterations.total),
            time(elapsed),
        ];
        head.extend(match end {
            Some(RunEnd::Completed) => None,
            Some(RunEnd::StoppedOnFailure) => Some("dừng ở chỗ hỏng đầu tiên".to_owned()),
            Some(RunEnd::TimedOut) => Some("hết giờ nên dừng giữa chừng".to_owned()),
            None => Some("bị dừng giữa chừng".to_owned()),
        });
        self.print("");
        self.print(&head.join(&self.dot()));

        let row = |name: &str, text: String| self.print(&format!("  {name}  {text}"));
        let counted = |total: u64, failed: u64, skipped: u64| {
            let mut text = total.to_string();
            if failed > 0 {
                text += &format!(
                    ", {}",
                    self.style.paint(Tone::Bad, &format!("hỏng {failed}"))
                );
            }
            if skipped > 0 {
                text += &format!(", bỏ qua {skipped}");
            }
            text
        };
        let requests = stats.requests;
        row(
            "Request",
            counted(requests.total, requests.failed, stats.skipped_requests),
        );
        if stats.tests.total + stats.skipped_tests > 0 {
            let tests = stats.tests;
            row(
                "Test   ",
                counted(tests.total, tests.failed, stats.skipped_tests),
            );
        }
        if stats.script_errors > 0 {
            let text = format!("lỗi {}", stats.script_errors);
            row("Script ", self.style.paint(Tone::Bad, &text));
        }
        if stats.received > 0 {
            row(
                "Trả lời",
                format!(
                    "trung bình {}, nhanh nhất {}, chậm nhất {}, nhận {}",
                    time(stats.times.average()),
                    time(stats.times.min),
                    time(stats.times.max),
                    size(stats.received)
                ),
            );
        }
    }

    /// Tổng kết khi chạy nhiều collection. `unrun` là tên những collection chưa tới lượt.
    pub fn totals(&self, runs: &[RunRecord], unrun: &[String]) {
        if runs.len() + unrun.len() < 2 {
            return;
        }
        let passed = runs.iter().filter(|run| run.passed()).count();
        self.print("");
        self.print(&format!(
            "Tổng cộng {} collection, {passed} đạt, {} hỏng",
            runs.len(),
            runs.len() - passed
        ));
        if !unrun.is_empty() {
            let names: Vec<_> = unrun.iter().map(|name| self.name(name)).collect();
            self.print(&format!("Chưa chạy: {}", names.join(", ")));
        }
    }

    pub fn written(&self, files: &[PathBuf]) {
        if files.is_empty() {
            return;
        }
        self.print("");
        self.print("Đã ghi");
        for file in files {
            self.print(&format!("  {}", file.display()));
        }
    }

    fn failures(&self, results: &Results) {
        if results.failures.is_empty() {
            return;
        }
        self.print("");
        self.print(&self.style.paint(Tone::Bad, "Chỗ hỏng"));
        for (index, failure) in results.failures.iter().enumerate() {
            let mut title = format!("{}. {}", index + 1, self.name(&failure.place));
            if results.stats.iterations.total > 1 {
                title += &format!("{}vòng {}", self.dot(), failure.iteration + 1);
            }
            self.print(&indented(2, &title));
            self.print(&indented(5, &self.name(&failure.what)));
            let detail = self.style.paint(Tone::Dim, &self.safe(&failure.detail));
            self.print(&indented(5, &detail));
        }
    }
}
