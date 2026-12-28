//! JUnit XML file for Jenkins, GitLab and other CI tools.

use std::{slice, time::Duration};

use s1post_report::{
    iso,
    junit::{self, Case, Problem, SEND, Suite},
};
use s1post_runner::{ItemOutcome, ItemReport};
use s1post_script::{Phase, ScriptError, TestStatus};

use super::RunRecord;
use crate::{
    ledger::{ItemRecord, phase_name, place},
    masks::Masks,
};

pub fn write(runs: &[RunRecord], masks: &Masks) -> String {
    let suites: Vec<_> = runs
        .iter()
        .flat_map(|run| {
            let done = run.results.items.iter();
            done.map(|record| suite(record, masks))
                .chain(cut_off(run, masks))
        })
        .collect();
    let elapsed: Duration = runs.iter().map(|run| run.elapsed).sum();
    junit::write(&suites, elapsed)
}

fn suite(record: &ItemRecord, masks: &Masks) -> Suite {
    let report = &record.report;
    let round = match report.iteration {
        0 => String::new(),
        iteration => format!(" (iteration {})", iteration + 1),
    };
    let class = [&report.item.parents[..], slice::from_ref(&report.item.name)].concat();
    Suite {
        name: masks.text(&(place(&report.item) + &round)),
        class: masks.text(&(class.join(".") + &round)),
        timestamp: iso(report.started_at),
        time: report.elapsed.as_secs_f64(),
        cases: cases(report, masks),
        warnings: report.warnings.iter().map(|w| masks.text(w)).collect(),
    }
}

/// A run cut short needs an error, otherwise CI sees that every test that ran passed.
fn cut_off(run: &RunRecord, masks: &Masks) -> Option<Suite> {
    let reason = run.cut_off()?;
    let running = run.results.running.as_ref();
    let collection = &run.collection.name;
    let ended_at = run.started_at + run.elapsed;
    let started_at = running.map_or(ended_at, |running| running.started_at);
    let class = running.map(|running| {
        let parents = running.item.parents.join(".");
        format!("{parents}.{}", running.item.name)
    });
    Some(Suite {
        name: masks.text(&running.map_or(collection.clone(), |r| place(&r.item))),
        class: masks.text(class.as_ref().unwrap_or(collection)),
        timestamp: iso(started_at),
        time: ended_at
            .duration_since(started_at)
            .unwrap_or_default()
            .as_secs_f64(),
        cases: vec![Case {
            name: SEND.to_owned(),
            problem: Some(unanswered("Interrupted", &reason, masks)),
        }],
        warnings: vec![],
    })
}

fn cases(report: &ItemReport, masks: &Masks) -> Vec<Case> {
    let problem = |tag, error: &ScriptError| Problem {
        tag,
        kind: masks.text(&error.name),
        message: masks.text(&error.message),
        detail: masks.text(error.stack.as_deref().unwrap_or_default()),
    };
    let mut cases = vec![];
    for phase in [Phase::PreRequest, Phase::Test] {
        if phase == Phase::Test
            && let Some(reason) = report.error()
        {
            let kind = match &report.outcome {
                ItemOutcome::Failed(error) => error.error.code(),
                _ => "NotSent",
            };
            cases.push(Case {
                name: SEND.to_owned(),
                problem: Some(unanswered(kind, &reason, masks)),
            });
        }
        let tests = report.tests.iter().filter(|test| test.phase == phase);
        cases.extend(tests.map(|test| Case {
            name: masks.text(&test.result.name),
            problem: match &test.result.status {
                TestStatus::Passed => None,
                TestStatus::Failed(error) => Some(problem("failure", error)),
                TestStatus::Skipped => Some(Problem::skipped()),
            },
        }));
        let when = phase_name(phase);
        let sends = report.send_failures.iter().filter(|f| f.phase == phase);
        cases.extend(sends.map(|failure| Case {
            name: masks.text(&format!("{when} script sends {}", failure.request)),
            problem: Some(unanswered(
                failure.code.unwrap_or("NotSent"),
                &failure.reason,
                masks,
            )),
        }));
        let scripts = report.script_errors.iter().filter(|f| f.phase == phase);
        cases.extend(scripts.map(|failure| Case {
            name: masks.text(&format!("{when} script of \"{}\"", failure.owner)),
            problem: Some(problem("error", &failure.error)),
        }));
    }
    if cases.is_empty() {
        // A request without tests still needs a case: Jenkins treats a file without tests as an error.
        cases.push(Case {
            name: SEND.to_owned(),
            problem: matches!(report.outcome, ItemOutcome::Skipped).then(Problem::skipped),
        });
    }
    cases
}

fn unanswered(kind: &str, reason: &str, masks: &Masks) -> Problem {
    Problem {
        tag: "error",
        kind: kind.to_owned(),
        message: masks.text(reason),
        detail: String::new(),
    }
}

#[cfg(test)]
mod tests {
    use s1post_runner::Redactor;

    use super::*;
    use crate::sample;

    #[test]
    fn every_result_has_a_line_that_ci_understands() {
        let masks = Masks::new(Redactor::new());
        let xml = write(&[sample::run_record()], &masks);
        assert_eq!(
            xml,
            r#"<?xml version="1.0" encoding="UTF-8"?>
<testsuites name="s1post" tests="6" failures="1" errors="2" time="0.150">
  <testsuite name="Sign in" timestamp="2025-01-02T03:04:05.000Z" tests="1" failures="0" errors="0" skipped="0" time="0.030">
    <testcase name="has a token" classname="Shop.Sign in" time="0.030"/>
    <system-out>undeclared variables: page</system-out>
  </testsuite>
  <testsuite name="Orders / Get order" timestamp="2025-01-02T03:04:06.000Z" tests="3" failures="1" errors="1" skipped="1" time="0.030">
    <testcase name="returns &lt;200&gt;" classname="Shop.Orders.Get order" time="0.030">
      <failure type="AssertionError" message="expected 404 to equal 200">AssertionError: expected 404 to equal 200&#10;    at Orders/test:3:5</failure>
    </testcase>
    <testcase name="has an order" classname="Shop.Orders.Get order" time="0.000"><skipped/></testcase>
    <testcase name="Test script of &quot;Orders&quot;" classname="Shop.Orders.Get order" time="0.000">
      <error type="TypeError" message="x is not a function">TypeError: x is not a function&#10;    at Orders/test:3:5</error>
    </testcase>
  </testsuite>
  <testsuite name="Orders / Delete order" timestamp="2025-01-02T03:04:07.000Z" tests="1" failures="0" errors="1" skipped="0" time="0.030">
    <testcase name="Send request" classname="Shop.Orders.Delete order" time="0.030">
      <error type="ECONNRESET" message="the server closed the connection before the response was complete"></error>
    </testcase>
  </testsuite>
  <testsuite name="Cleanup" timestamp="2025-01-02T03:04:08.000Z" tests="1" failures="0" errors="0" skipped="1" time="0.030">
    <testcase name="Send request" classname="Shop.Cleanup" time="0.030"><skipped/></testcase>
  </testsuite>
</testsuites>
"#
        );
    }
}
