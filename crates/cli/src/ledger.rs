//! Turns the events of a run into figures, a list of failures and records for reports.

use std::{
    mem,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, SystemTime},
};

use s1post_core::{Scopes, value_to_text};
use s1post_runner::{
    Delivery, Event, ItemInfo, ItemOutcome, ItemReport, Listener, Reveal, Source, hops,
};
use s1post_script::{LogLevel, Phase, TestStatus};
use serde_json::Value;

use crate::broken::{Broken, broken, how_it_failed};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Count {
    pub total: u64,
    pub failed: u64,
}

impl Count {
    fn add(&mut self, failed: bool) {
        self.total += 1;
        self.failed += u64::from(failed);
    }
}

#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub iterations: Count,
    /// Includes requests sent by scripts, not skipped ones. Failed means there was no response.
    pub requests: Count,
    pub skipped_requests: u64,
    /// Requests only built for preview, not sent.
    pub previews: u64,
    /// Does not count skipped tests.
    pub tests: Count,
    pub skipped_tests: u64,
    pub script_errors: u64,
    /// Bytes received, headers included.
    pub received: u64,
    pub times: Times,
}

/// Response time. Accumulated so millions of requests do not keep every value.
#[derive(Clone, Copy, Debug, Default)]
pub struct Times {
    count: u32,
    mean: f64,
    /// Sum of squared deviations, by Welford's algorithm.
    spread: f64,
    pub min: Duration,
    pub max: Duration,
}

impl Times {
    fn add(&mut self, time: Duration) {
        self.min = if self.count == 0 {
            time
        } else {
            self.min.min(time)
        };
        self.max = self.max.max(time);
        self.count += 1;
        let seconds = time.as_secs_f64();
        let before = seconds - self.mean;
        self.mean += before / f64::from(self.count);
        self.spread += before * (seconds - self.mean);
    }

    pub fn average(&self) -> Duration {
        rounded(self.mean)
    }

    pub fn deviation(&self) -> Duration {
        rounded((self.spread / f64::from(self.count.max(1))).sqrt())
    }
}

impl FromIterator<Duration> for Times {
    fn from_iter<I: IntoIterator<Item = Duration>>(all: I) -> Self {
        let mut times = Self::default();
        all.into_iter().for_each(|time| times.add(time));
        times
    }
}

/// Floating point is off by billionths of a second, so round to microseconds to hide it.
fn rounded(seconds: f64) -> Duration {
    Duration::from_micros((seconds * 1e6).round() as u64)
}

#[derive(Clone, Debug)]
pub struct Failure {
    pub place: String,
    pub iteration: u32,
    pub what: String,
    pub detail: String,
}

/// Everything that happened to one request, including earlier failed attempts.
#[derive(Clone, Debug)]
pub struct ItemRecord {
    pub report: Arc<ItemReport>,
    pub console: Vec<(LogLevel, String)>,
    pub traffic: Vec<(Source, Delivery)>,
}

#[derive(Debug, Default)]
pub struct Results {
    pub stats: Stats,
    pub failures: Vec<Failure>,
    /// Empty when no report needs it, since keeping every response takes a lot of memory.
    pub items: Vec<ItemRecord>,
    /// The variables as last seen, used when the run is cut short.
    pub scopes: Option<Scopes>,
    /// Requests still in progress when the run stopped.
    pub running: Option<Running>,
}

#[derive(Clone, Debug)]
pub struct Running {
    pub item: Arc<ItemInfo>,
    pub iteration: u32,
    pub started_at: SystemTime,
}

/// Gathers the console and exchanges of the running request into one record.
#[derive(Default)]
pub struct Gather {
    console: Vec<(LogLevel, String)>,
    traffic: Vec<(Source, Delivery)>,
}

impl Gather {
    /// Returns the record when a request finishes.
    pub fn on(&mut self, event: &Event) -> Option<ItemRecord> {
        match event {
            Event::Console { level, values, .. } => {
                self.console.push((*level, console_text(values)));
            }
            Event::Traffic { source, result, .. } => self.traffic.push((*source, result.clone())),
            Event::ItemFinished(report) => {
                return Some(ItemRecord {
                    report: report.clone(),
                    console: mem::take(&mut self.console),
                    traffic: mem::take(&mut self.traffic),
                });
            }
            _ => {}
        }
        None
    }
}

#[derive(Default)]
struct State {
    results: Results,
    /// Only present when the full record has to be kept.
    gather: Option<Gather>,
    iteration_failed: bool,
}

pub struct Ledger(Mutex<State>);

impl Ledger {
    pub fn new(keep_items: bool) -> Self {
        Self(Mutex::new(State {
            gather: keep_items.then(Gather::default),
            ..State::default()
        }))
    }

    pub fn take(&self) -> Results {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        mem::take(&mut state.results)
    }
}

impl Listener for Ledger {
    fn on(&self, event: &Event) {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let state = &mut *state;
        let record = state.gather.as_mut().and_then(|gather| gather.on(event));
        state.results.items.extend(record);
        match event {
            Event::Traffic { result, .. } => state.results.stats.received += received(result),
            Event::ItemFinished(report) => {
                state.iteration_failed |= report.failed();
                state.results.count(report);
                state.results.running = None;
            }
            Event::ItemStarted {
                item, iteration, ..
            } => {
                state.results.running = Some(Running {
                    item: item.clone(),
                    iteration: *iteration,
                    started_at: SystemTime::now(),
                });
            }
            Event::IterationFinished { .. } => {
                let failed = mem::take(&mut state.iteration_failed);
                state.results.stats.iterations.add(failed);
            }
            _ => {}
        }
    }

    fn reveal(&self, found: Reveal<'_>) {
        if let Reveal::Scopes(scopes) = found {
            let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            state.results.scopes = Some(scopes.clone());
        }
    }
}

impl Results {
    fn count(&mut self, report: &ItemReport) {
        let stats = &mut self.stats;
        match &report.outcome {
            ItemOutcome::Skipped => stats.skipped_requests += 1,
            outcome => stats.requests.add(matches!(
                outcome,
                ItemOutcome::NotSent(_) | ItemOutcome::Failed(_)
            )),
        }
        for index in 0..report.script_requests {
            stats
                .requests
                .add((index as usize) < report.send_failures.len());
        }
        stats.previews += u64::from(matches!(report.outcome, ItemOutcome::Preview { .. }));
        if let Some(exchange) = report.exchange() {
            stats.times.add(exchange.total_time());
        }
        for test in &report.tests {
            match test.result.status {
                TestStatus::Skipped => stats.skipped_tests += 1,
                TestStatus::Passed => stats.tests.add(false),
                TestStatus::Failed(_) => stats.tests.add(true),
            }
        }
        stats.script_errors += report.script_errors.len() as u64;
        self.failures.extend(failures(report));
    }
}

/// What went wrong with a request, for people to read.
fn failures(report: &ItemReport) -> Vec<Failure> {
    let describe = |problem| match problem {
        Broken::Test(test, error) => (test.result.name.clone(), error.to_string()),
        Broken::Script(failure) => {
            let phase = phase_name(failure.phase);
            let what = format!("{phase} script of \"{}\" failed", failure.owner);
            (what, failure.error.to_string())
        }
        Broken::Send(failure) => {
            let phase = phase_name(failure.phase);
            let what = format!("{phase} script could not send {}", failure.request);
            (what, failure.reason.clone())
        }
        Broken::Request(reason) => (how_it_failed(report).to_owned(), reason),
    };
    let all = broken(report).into_iter().map(describe);
    all.map(|(what, detail)| Failure {
        place: place(&report.item),
        iteration: report.iteration,
        what,
        detail,
    })
    .collect()
}

pub fn phase_name(phase: Phase) -> &'static str {
    match phase {
        Phase::PreRequest => "Pre-request",
        Phase::Test | Phase::Mock => "Test",
    }
}

/// "Folder / Subfolder / Request", without the collection name.
pub fn place(item: &ItemInfo) -> String {
    let folders = item.parents.iter().skip(1).map(String::as_str);
    let names: Vec<_> = folders.chain([item.name.as_str()]).collect();
    names.join(" / ")
}

/// The values of one `console.log` on one line. Strings print as is, everything else as JSON.
pub fn console_text(values: &[Value]) -> String {
    let one = |value: &Value| match value {
        Value::Null => "null".to_owned(),
        value => value_to_text(value),
    };
    values.iter().map(one).collect::<Vec<_>>().join(" ")
}

fn received(result: &Delivery) -> u64 {
    hops(result)
        .into_iter()
        .filter_map(|hop| hop.response.as_ref())
        .map(|response| response.header_bytes + response.body_bytes)
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample;

    fn results(keep: bool) -> Results {
        let ledger = Ledger::new(keep);
        for event in sample::events() {
            ledger.on(&event);
        }
        ledger.take()
    }

    #[test]
    fn counts_every_kind_of_result() {
        let Results { stats, .. } = results(false);
        assert_eq!(
            stats.iterations,
            Count {
                total: 1,
                failed: 1
            }
        );
        assert_eq!(
            stats.requests,
            Count {
                total: 4,
                failed: 1
            }
        );
        assert_eq!(stats.skipped_requests, 1);
        assert_eq!(
            stats.tests,
            Count {
                total: 2,
                failed: 1
            }
        );
        assert_eq!(stats.skipped_tests, 1);
        assert_eq!(stats.script_errors, 1);
        // Includes redirects and requests sent by scripts.
        assert_eq!(stats.received, 4 * 60 + 33 + 11 + 2);
        assert_eq!(stats.times.min, Duration::from_millis(22));
        assert_eq!(stats.times.average(), Duration::from_millis(22));
    }

    #[test]
    fn lists_what_broke_in_order() {
        let failures: Vec<_> = results(false)
            .failures
            .into_iter()
            .map(|f| (f.place, f.what, f.detail))
            .collect();
        let expected = [
            (
                "Orders / Get order",
                "returns <200>",
                "AssertionError: expected 404 to equal 200",
            ),
            (
                "Orders / Get order",
                "Test script of \"Orders\" failed",
                "TypeError: x is not a function",
            ),
            (
                "Orders / Delete order",
                "No response",
                "the server closed the connection before the response was complete",
            ),
        ];
        assert_eq!(
            failures,
            expected.map(|(a, b, c)| (a.to_owned(), b.to_owned(), c.to_owned()))
        );
    }

    #[test]
    fn keeps_full_records_only_when_asked() {
        assert!(results(false).items.is_empty());
        let items = results(true).items;
        assert_eq!(items.len(), 4);
        assert_eq!(items[0].console.len(), 1);
        assert_eq!(items[1].traffic.len(), 2);
        assert!(items[3].traffic.is_empty());
    }

    #[test]
    fn traffic_of_a_failed_attempt_stays_with_its_request() {
        let ledger = Ledger::new(true);
        let mut events = sample::events().into_iter();
        for event in events.by_ref().take(7) {
            ledger.on(&event);
        }
        let Some(Event::ItemFinished(report)) = events.next() else {
            unreachable!()
        };
        ledger.on(&Event::ItemRetried(report.clone()));
        for event in sample::events().into_iter().skip(5).take(3) {
            ledger.on(&event);
        }
        let results = ledger.take();
        assert_eq!(results.items.len(), 1);
        assert_eq!(results.items[0].traffic.len(), 2);
        assert_eq!(
            results.stats.requests,
            Count {
                total: 1,
                failed: 0
            }
        );
        assert_eq!(
            results.stats.tests,
            Count {
                total: 1,
                failed: 0
            }
        );
    }

    #[test]
    fn deviation_matches_the_textbook() {
        let times: Times = [2, 4, 4, 4, 5, 5, 7, 9]
            .into_iter()
            .map(Duration::from_millis)
            .collect();
        assert_eq!(times.average(), Duration::from_millis(5));
        assert_eq!(times.deviation(), Duration::from_millis(2));
        assert_eq!(
            (times.min, times.max),
            (Duration::from_millis(2), Duration::from_millis(9))
        );
        assert_eq!(Times::default().deviation(), Duration::ZERO);
    }
}
