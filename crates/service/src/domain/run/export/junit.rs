//! A JUnit file in the same layout as `s1post run`, so CI reads both alike.

use std::{io::Write, time::Duration};

use s1post_report::junit::{self, Case, Problem, SEND, Suite};

use super::{One, Source, Written, iso};
use crate::domain::{
    request::report::{ScriptPhase, SendState, TestState, TestView},
    run::result::{RowOutcome, RunState},
};

pub(super) fn write(source: &Source<'_>, out: &mut impl Write) -> Written {
    let mut suites = vec![];
    source.each(|one| {
        suites.push(suite(&one));
        Ok(())
    })?;
    suites.extend(cut_off(source));
    let elapsed = Duration::from_secs_f64((source.run.entry.elapsed / 1000.0).max(0.0));
    out.write_all(junit::write(&suites, elapsed).as_bytes())?;
    Ok(())
}

fn suite(one: &One<'_>) -> Suite {
    let round = match one.row.iteration {
        0 => String::new(),
        iteration => format!(" (iteration {})", iteration + 1),
    };
    let path = &one.info.path;
    let name = std::slice::from_ref(&one.info.name);
    let folders = path.get(1..).unwrap_or_default();
    Suite {
        name: [folders, name].concat().join(" / ") + &round,
        class: [&path[..], name].concat().join(".") + &round,
        timestamp: iso(one.detail.report.at),
        time: one.row.elapsed / 1000.0,
        cases: cases(one),
        warnings: one.detail.report.warnings.clone(),
    }
}

/// A cut-off run needs a failure, or CI sees every test that ran as passing.
fn cut_off(source: &Source<'_>) -> Option<Suite> {
    let entry = &source.run.entry;
    let why = match entry.state {
        RunState::TimedOut => "the run timed out before finishing",
        RunState::Stopped | RunState::Interrupted | RunState::Running => {
            "the run was stopped before finishing"
        }
        RunState::Completed | RunState::StoppedOnFailure => return None,
    };
    Some(Suite {
        name: entry.name.clone(),
        class: entry.name.clone(),
        timestamp: iso(entry.at + entry.elapsed as i64),
        time: 0.0,
        cases: vec![Case {
            name: SEND.to_owned(),
            problem: Some(error("Interrupted", why, "")),
        }],
        warnings: vec![],
    })
}

fn cases(one: &One<'_>) -> Vec<Case> {
    let report = &one.detail.report;
    let mut cases = vec![];
    for phase in [ScriptPhase::BeforeRequest, ScriptPhase::AfterResponse] {
        let failure = report.error.as_ref();
        if let Some(failure) = failure.filter(|_| phase == ScriptPhase::AfterResponse) {
            let kind = match report.state {
                SendState::NotSent => "NotSent",
                _ => &failure.code,
            };
            cases.push(Case {
                name: SEND.to_owned(),
                problem: Some(error(kind, &failure.message, "")),
            });
        }
        let tests = report.tests.iter().filter(|test| test.phase == phase);
        cases.extend(tests.map(case));
        let when = match phase {
            ScriptPhase::BeforeRequest => "before request",
            ScriptPhase::AfterResponse => "test",
        };
        let sends = one
            .detail
            .lost_sends
            .iter()
            .filter(|send| send.phase == phase);
        cases.extend(sends.map(|send| Case {
            name: format!("{when} script sends {}", send.request),
            problem: Some(error(
                send.code.as_deref().unwrap_or("NotSent"),
                &send.message,
                "",
            )),
        }));
        let scripts = report.script_errors.iter().filter(|one| one.phase == phase);
        cases.extend(scripts.map(|script| Case {
            name: format!("{when} script of \"{}\"", script.owner),
            problem: Some(error(
                &script.name,
                &script.message,
                script.stack.as_deref().unwrap_or_default(),
            )),
        }));
    }
    if cases.is_empty() {
        // A request without tests still needs a case: Jenkins treats a file with no test as an
        // error.
        cases.push(Case {
            name: SEND.to_owned(),
            problem: (one.row.outcome == RowOutcome::Skipped).then(Problem::skipped),
        });
    }
    cases
}

fn case(test: &TestView) -> Case {
    Case {
        name: test.name.clone(),
        problem: match test.state {
            TestState::Passed => None,
            TestState::Skipped => Some(Problem::skipped()),
            TestState::Failed => Some(Problem {
                tag: "failure",
                ..error(
                    "AssertionError",
                    test.message.as_deref().unwrap_or_default(),
                    "",
                )
            }),
        },
    }
}

fn error(kind: &str, message: &str, detail: &str) -> Problem {
    Problem {
        tag: "error",
        kind: kind.to_owned(),
        message: message.to_owned(),
        detail: detail.to_owned(),
    }
}
