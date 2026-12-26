//! Trang HTML cùng khuôn với `s1post run`, mở được khi không có mạng.

use std::io::Write;

use base64::{Engine, engine::general_purpose::STANDARD};
use s1post_core::value_to_text;
use serde_json::{Map, Value, json};

use super::{One, Source, Written, iso};
use crate::domain::{
    request::report::{BodyPreview, HopView, Pair, ScriptPhase, TestState, TimingsView},
    run::result::{RowOutcome, RunLine, RunState},
};

/// Body dài hơn thế này bị cắt, để trình duyệt còn mở nổi file.
const LONGEST_BODY: usize = 200_000;

pub(super) fn write(source: &Source<'_>, out: &mut impl Write) -> Written {
    let mut items = vec![];
    let (mut skipped, mut broken_scripts) = (0, 0);
    source.each(|one| {
        let report = &one.detail.report;
        let tests = report.tests.iter();
        skipped += tests
            .filter(|test| test.state == TestState::Skipped)
            .count();
        broken_scripts += report.script_errors.len();
        items.push(item(&one));
        Ok(())
    })?;
    let entry = &source.run.entry;
    let counts = &entry.counts;
    let about = json!({
        "name": entry.name,
        "environment": Some(&entry.environment_name).filter(|name| !name.is_empty()),
        "startedAt": iso(entry.at),
        "elapsed": entry.elapsed,
        "end": entry.state,
        "cutOff": match entry.state {
            RunState::TimedOut => Some("lần chạy hết giờ, chưa chạy hết"),
            RunState::Stopped | RunState::Interrupted | RunState::Running => {
                Some("lần chạy bị dừng giữa chừng, chưa chạy hết")
            }
            RunState::Completed | RunState::StoppedOnFailure => None,
        },
        "failures": counts.failed + counts.errors,
        "requests": counts.done,
        "requestsFailed": counts.errors,
        "requestsSkipped": counts.skipped,
        "tests": counts.tests,
        "testsFailed": counts.tests_failed,
        "testsSkipped": skipped,
        "scriptErrors": broken_scripts,
        "received": source.run.summary.as_ref().map_or(0, |summary| summary.received),
    });
    out.write_all(s1post_report::page(&[about], &items).as_bytes())?;
    Ok(())
}

fn phase(phase: ScriptPhase) -> &'static str {
    match phase {
        ScriptPhase::BeforeRequest => "prerequest",
        ScriptPhase::AfterResponse => "test",
    }
}

fn item(one: &One<'_>) -> Value {
    let report = &one.detail.report;
    let tests = report.tests.iter().map(|test| {
        let mut view = json!({
            "name": test.name, "status": test.state, "owner": test.owner, "phase": phase(test.phase),
        });
        if let Some(message) = &test.message {
            view["error"] = json!({"name": "AssertionError", "message": message, "stack": null});
        }
        view
    });
    let script_errors = report.script_errors.iter().map(|problem| {
        json!({
            "name": problem.name, "message": problem.message, "stack": problem.stack,
            "owner": problem.owner, "phase": phase(problem.phase),
        })
    });
    let lost = one.detail.lost_sends.iter().map(|send| {
        json!({
            "request": send.request, "code": send.code, "message": send.message,
            "phase": phase(send.phase),
        })
    });
    let error = report.error.as_ref().map(|error| &error.message);
    json!({
        "run": 0,
        "id": one.info.id,
        "name": one.info.name,
        "parents": one.info.path,
        "iteration": one.row.iteration,
        "attempt": one.row.attempt,
        "startedAt": iso(report.at),
        "elapsed": one.row.elapsed,
        "result": match one.row.outcome {
            RowOutcome::Passed => "passed",
            RowOutcome::Failed | RowOutcome::Error => "failed",
            RowOutcome::Skipped => "skipped",
        },
        "error": error,
        "tests": tests.collect::<Vec<_>>(),
        "scriptErrors": script_errors.collect::<Vec<_>>(),
        "sendFailures": lost.collect::<Vec<_>>(),
        "warnings": report.warnings,
        "console": one.detail.lines.iter().filter_map(line).collect::<Vec<_>>(),
        "traffic": if report.hops.is_empty() { vec![] } else { vec![json!({
            "source": "request",
            "error": error.map(|message| json!({"message": message})),
            "hops": hops(one),
        })] },
    })
}

fn line(line: &RunLine) -> Option<Value> {
    match line {
        RunLine::Log { level, values } => {
            let words = values.iter().map(|value| match value {
                Value::Null => "null".to_owned(),
                value => value_to_text(value),
            });
            let text = words.collect::<Vec<_>>().join(" ");
            Some(json!({"level": level, "text": text}))
        }
        // Các dòng khác đã có chỗ riêng trong trang.
        _ => None,
    }
}

fn hops(one: &One<'_>) -> Vec<Value> {
    let hops = &one.detail.report.hops;
    let last = hops.len().saturating_sub(1);
    let hops = hops.iter().enumerate();
    // Chỉ body của lượt cuối được giữ.
    hops.map(|(at, hop)| self::hop(hop, one.body.as_deref().filter(|_| at == last)))
        .collect()
}

fn hop(hop: &HopView, body: Option<&[u8]>) -> Value {
    json!({
        "request": {
            "method": hop.method,
            "url": hop.url,
            "version": hop.version,
            "headers": headers(&hop.headers),
            "body": sent(&hop.body),
            "bodyBytes": hop.body_bytes,
        },
        "response": hop.response.as_ref().map(|response| json!({
            "status": response.status,
            "reason": response.reason,
            "version": response.version,
            "headers": headers(&response.headers),
            "body": received(body, response.body_bytes),
            "bodyBytes": response.body_bytes,
        })),
        "timings": timings(&hop.timings),
    })
}

fn headers(pairs: &[Pair]) -> Vec<Value> {
    let pairs = pairs.iter();
    pairs.map(|pair| json!([pair.name, pair.value])).collect()
}

fn sent(body: &BodyPreview) -> Vec<Value> {
    match &body.text {
        _ if body.bytes == 0 => vec![],
        Some(text) => {
            let mut view = json!({"text": text});
            if body.truncated {
                view["cut"] = body.bytes.saturating_sub(text.len() as u64).into();
            }
            vec![view]
        }
        None => vec![json!({"omitted": "không phải là chữ"})],
    }
}

fn received(body: Option<&[u8]>, bytes: u64) -> Value {
    let Some(body) = body else {
        return match bytes {
            0 => json!({"text": ""}),
            _ => json!({"omitted": "không được giữ lại"}),
        };
    };
    let (mut view, cut) = match std::str::from_utf8(body) {
        Ok(text) => {
            let end = text.floor_char_boundary(LONGEST_BODY);
            (json!({"text": text[..end]}), text.len() - end)
        }
        Err(_) => {
            // Bội số của 3 để đoạn base64 bị cắt vẫn giải mã được.
            let end = body.len().min(LONGEST_BODY / 3 * 3);
            let text = STANDARD.encode(&body[..end]);
            (json!({"base64": text}), body.len() - end)
        }
    };
    if cut > 0 {
        view["cut"] = cut.into();
    }
    view
}

fn timings(timings: &TimingsView) -> Value {
    let steps = [
        ("dns", timings.dns),
        ("tcp", timings.tcp),
        ("tls", timings.tls),
        ("send", Some(timings.send)),
        ("wait", Some(timings.wait)),
        ("download", Some(timings.download)),
        ("total", Some(timings.total)),
    ];
    let known = steps.into_iter();
    let known = known.filter_map(|(name, spent)| Some((name.to_owned(), spent?.into())));
    Value::Object(known.collect::<Map<_, _>>())
}
