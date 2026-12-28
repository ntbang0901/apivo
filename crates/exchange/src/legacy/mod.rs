//! Shared parts for bringing over test suites of other tools: variables, secrets and `pm` scripts.

pub mod address;
pub mod check;
pub mod clash;
#[cfg(test)]
mod fuzz;
pub mod path;
pub mod paths;
pub mod regex;
pub mod report;
#[cfg(test)]
mod report_tests;
mod rewrite;
#[cfg(test)]
pub(crate) mod run_tests;
pub mod script;
#[cfg(test)]
mod secret_tests;
pub mod secrets;
pub mod table;
pub mod variables;

/// A line short enough to be a test name.
pub fn short(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= 40 {
        return line;
    }
    let start: String = line.chars().take(39).collect();
    start + "…"
}
