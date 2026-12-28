//! The summary printed after a run.

use std::{path::PathBuf, time::Duration};

use s1post_core::plural;
use s1post_runner::RunEnd;

use super::{Terminal, indented};
use crate::{
    ledger::Results,
    report::RunRecord,
    text::{Tone, size, time},
};

impl Terminal {
    /// `end` is `None` when the user stopped the run.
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
            (true, 0) => self.style.paint(Tone::Good, "PASSED"),
            (true, _) => self.style.paint(Tone::Strong, "NOTHING SENT"),
            (false, _) => self.style.paint(Tone::Bad, "FAILED"),
        };
        let mut head = vec![
            verdict,
            plural(stats.iterations.total, "iteration"),
            time(elapsed),
        ];
        head.extend(match end {
            Some(RunEnd::Completed) => None,
            Some(RunEnd::StoppedOnFailure) => Some("stopped at the first failure".to_owned()),
            Some(RunEnd::TimedOut) => Some("stopped because time ran out".to_owned()),
            None => Some("stopped midway".to_owned()),
        });
        self.print("");
        self.print(&head.join(&self.dot()));

        let row = |name: &str, text: String| self.print(&format!("  {name}  {text}"));
        let counted = |total: u64, failed: u64, skipped: u64| {
            let mut text = total.to_string();
            if failed > 0 {
                text += &format!(
                    ", {}",
                    self.style.paint(Tone::Bad, &format!("{failed} failed"))
                );
            }
            if skipped > 0 {
                text += &format!(", {skipped} skipped");
            }
            text
        };
        let requests = stats.requests;
        row(
            "Requests",
            counted(requests.total, requests.failed, stats.skipped_requests),
        );
        if stats.tests.total + stats.skipped_tests > 0 {
            let tests = stats.tests;
            row(
                "Tests   ",
                counted(tests.total, tests.failed, stats.skipped_tests),
            );
        }
        if stats.script_errors > 0 {
            let text = plural(stats.script_errors, "error");
            row("Scripts ", self.style.paint(Tone::Bad, &text));
        }
        if stats.received > 0 {
            row(
                "Timing  ",
                format!(
                    "average {}, fastest {}, slowest {}, received {}",
                    time(stats.times.average()),
                    time(stats.times.min),
                    time(stats.times.max),
                    size(stats.received)
                ),
            );
        }
    }

    /// Totals when several collections ran. `unrun` names those that did not get a turn.
    pub fn totals(&self, runs: &[RunRecord], unrun: &[String]) {
        if runs.len() + unrun.len() < 2 {
            return;
        }
        let passed = runs.iter().filter(|run| run.passed()).count();
        self.print("");
        self.print(&format!(
            "Total: {}, {passed} passed, {} failed",
            plural(runs.len(), "collection"),
            runs.len() - passed
        ));
        if !unrun.is_empty() {
            let names: Vec<_> = unrun.iter().map(|name| self.name(name)).collect();
            self.print(&format!("Not run: {}", names.join(", ")));
        }
    }

    pub fn written(&self, files: &[PathBuf]) {
        if files.is_empty() {
            return;
        }
        self.print("");
        self.print("Written");
        for file in files {
            self.print(&format!("  {}", file.display()));
        }
    }

    fn failures(&self, results: &Results) {
        if results.failures.is_empty() {
            return;
        }
        self.print("");
        self.print(&self.style.paint(Tone::Bad, "Failures"));
        for (index, failure) in results.failures.iter().enumerate() {
            let mut title = format!("{}. {}", index + 1, self.name(&failure.place));
            if results.stats.iterations.total > 1 {
                title += &format!("{}iteration {}", self.dot(), failure.iteration + 1);
            }
            self.print(&indented(2, &title));
            self.print(&indented(5, &self.name(&failure.what)));
            let detail = self.style.paint(Tone::Dim, &self.safe(&failure.detail));
            self.print(&indented(5, &detail));
        }
    }
}
