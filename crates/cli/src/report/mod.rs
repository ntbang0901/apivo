//! Reports of a run: printed to the terminal and written to files.

pub mod files;
pub mod har;
mod html;
mod json;
mod junit;
pub mod ndjson;
pub mod record;
pub mod terminal;

use std::time::{Duration, SystemTime};

use s1post_core::Scopes;
use s1post_model::Collection;
use s1post_runner::RunEnd;

use crate::ledger::{Results, place};

/// The result of one collection, the input of every file report.
pub struct RunRecord {
    pub collection: Collection,
    /// Variables at the end.
    pub scopes: Scopes,
    pub started_at: SystemTime,
    pub elapsed: Duration,
    /// Planned iterations and requests per iteration.
    pub iterations: u32,
    pub requests: usize,
    /// `None` when the user stopped the run.
    pub end: Option<RunEnd>,
    pub results: Results,
}

impl RunRecord {
    pub fn passed(&self) -> bool {
        self.end == Some(RunEnd::Completed) && self.results.failures.is_empty()
    }

    /// Where and why the run was cut short. Stopping at a failure does not count.
    pub fn cut_off(&self) -> Option<String> {
        let why = match self.end {
            Some(RunEnd::TimedOut) => "the run timed out",
            None => "the run was stopped",
            Some(RunEnd::Completed | RunEnd::StoppedOnFailure) => return None,
        };
        Some(match &self.results.running {
            Some(running) => {
                let round = match running.iteration {
                    0 => String::new(),
                    done => format!(" in iteration {}", done + 1),
                };
                format!(
                    "{why} while \"{}\" was still running{round}",
                    place(&running.item)
                )
            }
            None => format!("{why} before it finished"),
        })
    }
}
