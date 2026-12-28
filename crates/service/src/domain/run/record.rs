//! Turns a just finished request into a list row and its details, with secrets masked.

use std::time::UNIX_EPOCH;

use s1post_core::{Scope, Variable, value_in_request};
use s1post_runner::{Delivery, ItemOutcome, ItemReport, SendFailure, Source};

use super::{
    live::{Done, Line},
    result::{Detail, LostSend, RowOutcome, RunDatum, RunLine, RunRow},
};
use crate::{
    domain::{
        console::{Level, TrafficSource},
        history::hide::Hider,
        request::report::{HopView, SendReport, TestState, millis},
    },
    space::lock,
};

/// Longer error messages are cut, since they only need to be recognised. The full one is in the
/// details.
const PROBLEM: usize = 300;

pub(super) struct Recorded {
    pub row: RunRow,
    pub detail: Detail,
    /// The response body, not masked.
    pub body: Option<bytes::Bytes>,
}

pub(super) fn record(done: &Done, seq: u32) -> Recorded {
    let Done {
        scene,
        item,
        report,
        row: cells,
        trace,
    } = done;
    let owners = scene.owners(&report.item.id);
    let hider = &*lock(&scene.hider);
    let redactor = hider.redactor();
    let hops = trace.own.iter().flat_map(s1post_runner::hops);
    let hops = hops.map(|hop| HopView::of(hop, redactor)).collect();
    let at = report.started_at.duration_since(UNIX_EPOCH);
    let at = at.map_or(0, |since| since.as_millis() as i64);
    let mut shown = SendReport::of(String::new(), at, report, hops, &owners, redactor);
    shown.bar(&trace.barred);
    let shown = hider.report(&shown);
    let mut lines: Vec<RunLine> = trace.lines.iter().map(|one| line(one, hider)).collect();
    if trace.more > 0 {
        lines.push(RunLine::More { count: trace.more });
    }
    let counted = shown
        .tests
        .iter()
        .filter(|test| test.state != TestState::Skipped);
    let passed = shown
        .tests
        .iter()
        .filter(|test| test.state == TestState::Passed);
    let row = RunRow {
        seq,
        iteration: report.iteration,
        item: *item,
        outcome: outcome(report),
        status: shown.response.as_ref().map(|response| response.status),
        elapsed: shown.elapsed,
        size: shown.response.as_ref().map_or(0, |response| response.size),
        passed: passed.count() as u32,
        tests: counted.count() as u32,
        attempt: report.attempt,
        warnings: shown.warnings.len() as u32,
        problem: problem(report, &shown, hider),
    };
    Recorded {
        row,
        body: report
            .exchange()
            .map(|exchange| exchange.response().body.clone()),
        detail: Detail {
            report: shown,
            lines,
            data: data(cells, hider),
            body_dropped: false,
            lost_sends: report
                .send_failures
                .iter()
                .map(|failure| lost(failure, hider))
                .collect(),
        },
    }
}

fn data(row: &Scope, hider: &Hider) -> Vec<RunDatum> {
    let cell = |variable: &Variable| {
        let value = value_in_request(&variable.value);
        RunDatum {
            name: hider.name(&variable.key),
            value: hider.field(&variable.key, &value),
        }
    };
    row.values.iter().map(cell).collect()
}

fn outcome(report: &ItemReport) -> RowOutcome {
    match &report.outcome {
        ItemOutcome::NotSent(_) | ItemOutcome::Failed(_) => RowOutcome::Error,
        _ if report.failed() => RowOutcome::Failed,
        ItemOutcome::Skipped => RowOutcome::Skipped,
        ItemOutcome::Answered(_) | ItemOutcome::Called(_) | ItemOutcome::Preview { .. } => {
            RowOutcome::Passed
        }
    }
}

/// The first failure reason. `shown` is masked.
fn problem(report: &ItemReport, shown: &SendReport, hider: &Hider) -> Option<String> {
    let failure = shown.error.as_ref().map(|error| error.message.clone());
    let test = || {
        let mut tests = shown.tests.iter();
        let test = tests.find(|test| test.state == TestState::Failed)?;
        Some(match &test.message {
            Some(message) => format!("{}: {message}", test.name),
            None => test.name.clone(),
        })
    };
    let script = || {
        let problem = shown.script_errors.first()?;
        Some(format!("{}: {}", problem.name, problem.message))
    };
    let send = || {
        let failure = report.send_failures.first()?;
        Some(hider.text(&format!("{}: {}", failure.request, failure.reason)))
    };
    let text = failure.or_else(test).or_else(script).or_else(send)?;
    Some(short(text))
}

fn lost(failure: &SendFailure, hider: &Hider) -> LostSend {
    LostSend {
        phase: failure.phase.into(),
        request: hider.text(&failure.request),
        code: failure.code.map(str::to_owned),
        message: hider.text(&failure.reason),
    }
}

pub(super) fn short(text: String) -> String {
    if text.len() <= PROBLEM {
        return text;
    }
    format!("{}…", &text[..text.floor_char_boundary(PROBLEM)])
}

fn line(line: &Line, hider: &Hider) -> RunLine {
    match line {
        Line::Log(level, values) => RunLine::Log {
            level: Level::from(*level),
            values: hider.values(values),
        },
        Line::Warning(text) => RunLine::Warning {
            text: hider.text(text),
        },
        Line::Sent(source, result) => sent(*source, result, hider),
        Line::Retried(report) => {
            let first = report.failed_tests().next();
            let text = report.error().or_else(|| {
                let script = report.script_errors.first();
                let script = script.map(|failure| failure.error.message.clone());
                first.map(|test| test.result.name.clone()).or(script)
            });
            let status = report.exchange().map(|exchange| exchange.response().status);
            let text = text.or_else(|| status.map(|status| status.to_string()));
            RunLine::Retried {
                attempt: report.attempt,
                problem: short(hider.text(&text.unwrap_or_default())),
            }
        }
    }
}

fn sent(source: Source, result: &Delivery, hider: &Hider) -> RunLine {
    let hops = s1post_runner::hops(result);
    let first = hops.first().map(|hop| &hop.request);
    let last = hops.last().and_then(|hop| hop.response.as_ref());
    RunLine::Sent {
        source: TrafficSource::from(source),
        method: first.map_or_else(String::new, |request| request.method.clone()),
        url: first.map_or_else(String::new, |request| hider.url(&request.url.to_string())),
        status: last.map(|response| response.status),
        elapsed: hops.iter().map(|hop| millis(hop.timings.total)).sum(),
        error: result
            .as_ref()
            .err()
            .map(|error| hider.text(&error.to_string())),
    }
}
