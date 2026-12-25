//! Một request đã chạy ở dạng JSON, dùng cho file ndjson, báo cáo HTML và `send --json`.

use std::mem;

use base64::{Engine, engine::general_purpose::STANDARD};
use s1post_core::{Body, Connection, Headers, Hop, Part, Response, Timings};
use s1post_runner::{Delivery, ItemOutcome, RunEnd, Source, hops, reason_phrase};
use s1post_script::{LogLevel, Phase, ScriptError, TestStatus};
use serde_json::{Map, Value, json};

use super::RunRecord;
use crate::{
    clock::{iso, millis},
    ledger::ItemRecord,
    masks::Masks,
    text::decode,
};

/// Tổng kết của cả lần chạy.
pub fn run(run: &RunRecord, masks: &Masks) -> Value {
    let stats = &run.results.stats;
    json!({
        "name": masks.text(&run.collection.name),
        "environment": run.scopes.environment.name.as_deref().map(|name| masks.text(name)),
        "startedAt": iso(run.started_at),
        "elapsed": millis(run.elapsed),
        "end": match run.end {
            Some(RunEnd::Completed) => "completed",
            Some(RunEnd::StoppedOnFailure) => "stoppedOnFailure",
            Some(RunEnd::TimedOut) => "timedOut",
            None => "interrupted",
        },
        "cutOff": run.cut_off().map(|reason| masks.text(&reason)),
        "failures": run.results.failures.len(),
        "requests": stats.requests.total,
        "requestsFailed": stats.requests.failed,
        "requestsSkipped": stats.skipped_requests,
        "tests": stats.tests.total,
        "testsFailed": stats.tests.failed,
        "testsSkipped": stats.skipped_tests,
        "scriptErrors": stats.script_errors,
        "received": stats.received,
    })
}

/// `longest` là số byte body nhiều nhất được giữ lại, `None` là giữ hết.
pub fn item(record: &ItemRecord, masks: &Masks, longest: Option<usize>) -> Value {
    let report = &record.report;
    let tests = report.tests.iter().map(|test| {
        let (status, error) = match &test.result.status {
            TestStatus::Passed => ("passed", None),
            TestStatus::Failed(error) => ("failed", Some(error)),
            TestStatus::Skipped => ("skipped", None),
        };
        let mut view = json!({"name": test.result.name, "status": status, "owner": test.owner, "phase": phase(test.phase)});
        if let Some(error) = error {
            view["error"] = script_error(error);
        }
        view
    });
    let script_errors = report.script_errors.iter().map(|failure| {
        let mut view = script_error(&failure.error);
        view["owner"] = failure.owner.as_str().into();
        view["phase"] = phase(failure.phase).into();
        view
    });
    let send_failures = report.send_failures.iter().map(|failure| {
        json!({
            "request": failure.request,
            "code": failure.code,
            "message": failure.reason,
            "phase": phase(failure.phase),
        })
    });
    let console = record
        .console
        .iter()
        .map(|(level, text)| json!({"level": level_name(*level), "text": masks.body(text)}));
    let mut view = json!({
        "id": report.item.id,
        "name": report.item.name,
        "parents": report.item.parents,
        "iteration": report.iteration,
        "attempt": report.attempt,
        "startedAt": iso(report.started_at),
        "elapsed": millis(report.elapsed),
        "result": match report.outcome {
            _ if report.failed() => "failed",
            ItemOutcome::Skipped => "skipped",
            ItemOutcome::Preview(_) => "preview",
            _ => "passed",
        },
        "error": report.error(),
        "tests": tests.collect::<Vec<_>>(),
        "scriptErrors": script_errors.collect::<Vec<_>>(),
        "sendFailures": send_failures.collect::<Vec<_>>(),
        "warnings": report.warnings,
        "console": console.collect::<Vec<_>>(),
    });
    view = masks.value(view);
    // Các phần dưới đây tự che lấy, vì header và ô của form phải che theo tên của chúng.
    if let ItemOutcome::Preview(request) = &report.outcome {
        view["preview"] = json!({
            "method": masks.text(&request.method),
            "url": masks.url(&request.url.to_string()),
            "headers": headers(&request.headers, masks),
            "body": sent_body(&request.body, masks, longest),
        });
    }
    view["traffic"] = record
        .traffic
        .iter()
        .map(|(source, result)| traffic(*source, result, masks, longest))
        .collect();
    view
}

fn traffic(source: Source, result: &Delivery, masks: &Masks, longest: Option<usize>) -> Value {
    let source = match source {
        Source::Request => "request",
        Source::Login => "login",
        Source::Script => "script",
        Source::Nested => "nested",
    };
    let error = result.as_ref().err().map(
        |error| json!({"code": error.error.code(), "message": masks.text(&error.to_string())}),
    );
    let hops: Vec<_> = hops(result)
        .into_iter()
        .map(|one| hop(one, masks, longest))
        .collect();
    json!({"source": source, "error": error, "hops": hops})
}

fn hop(hop: &Hop, masks: &Masks, longest: Option<usize>) -> Value {
    let sent = &hop.request;
    json!({
        "request": {
            "method": masks.text(&sent.method),
            "url": masks.url(&sent.url.to_string()),
            "version": sent.version.to_string(),
            "headers": headers(&sent.headers, masks),
            "body": sent_body(&sent.body, masks, longest),
            "bodyBytes": sent.body_bytes,
        },
        "response": hop.response.as_ref().map(|r| response(r, masks, longest)),
        "timings": timings(&hop.timings),
        "connection": hop.connection.as_ref().map(|c| connection(c, masks)),
    })
}

fn response(response: &Response, masks: &Masks, longest: Option<usize>) -> Value {
    let reason = match response.reason.as_str() {
        "" => reason_phrase(response.status),
        reason => reason,
    };
    let mut view = json!({
        "status": response.status,
        "reason": masks.text(reason),
        "version": response.version.to_string(),
        "headers": headers(&response.headers, masks),
        "body": content(&response.body, response.headers.get("Content-Type"), masks, longest),
        "bodyBytes": response.body_bytes,
    });
    if !response.trailers.is_empty() {
        view["trailers"] = headers(&response.trailers, masks);
    }
    if let Some(error) = &response.decode_error {
        view["decodeError"] = error.as_str().into();
    }
    view
}

pub fn headers(headers: &Headers, masks: &Masks) -> Value {
    headers
        .iter()
        .map(|header| masks.header(header).to_vec())
        .collect()
}

/// Chữ thì là `{text}`, dữ liệu nhị phân thì là `{base64}`. Bị cắt thì có thêm `cut` là số byte đã bỏ.
/// Dữ liệu nhị phân có bí mật thì là `{omitted}`, kèm lý do.
fn content(body: &[u8], kind: Option<&str>, masks: &Masks, longest: Option<usize>) -> Value {
    let (mut view, cut) = match decode(body, kind) {
        Some(text) => {
            // Che trước khi cắt, nếu không thì nửa đầu của một bí mật nằm ngay chỗ cắt sẽ lộ ra.
            let text = masks.body(&text);
            let mut end = longest.map_or(text.len(), |longest| longest.min(text.len()));
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            (json!({"text": text[..end]}), text.len() - end)
        }
        None if !masks.allows(body) => return json!({"omitted": "có bí mật nên không ghi ra"}),
        None => {
            // Bội số của 3 để đoạn base64 bị cắt vẫn giải mã được.
            let end = match longest {
                Some(longest) if longest < body.len() => longest / 3 * 3,
                _ => body.len(),
            };
            (
                json!({"base64": STANDARD.encode(&body[..end])}),
                body.len() - end,
            )
        }
    };
    if cut > 0 {
        view["cut"] = cut.into();
    }
    view
}

fn sent_body(body: &Body, masks: &Masks, longest: Option<usize>) -> Value {
    let mut shown = vec![];
    let mut bytes = vec![];
    // Tên ô và giá trị của form nằm ở hai phần liền nhau, phải nối lại mới biết ô nào là bí mật.
    let flush = |bytes: &mut Vec<u8>, shown: &mut Vec<Value>| {
        if !bytes.is_empty() {
            shown.push(content(&mem::take(bytes), None, masks, longest));
        }
    };
    for part in body.parts() {
        match part {
            Part::Bytes(more) => bytes.extend_from_slice(more),
            Part::File { path, len } => {
                flush(&mut bytes, &mut shown);
                shown.push(json!({"file": masks.text(&path.display().to_string()), "size": len}));
            }
        }
    }
    flush(&mut bytes, &mut shown);
    shown.into()
}

pub fn timings(timings: &Timings) -> Value {
    let mut view = Map::new();
    let steps = [
        ("dns", timings.dns),
        ("tcp", timings.tcp),
        ("tls", timings.tls),
        ("send", Some(timings.send)),
        ("wait", Some(timings.wait)),
        ("download", Some(timings.download)),
        ("total", Some(timings.total)),
    ];
    for (name, spent) in steps {
        if let Some(spent) = spent {
            view.insert(name.to_owned(), millis(spent).into());
        }
    }
    Value::Object(view)
}

fn connection(connection: &Connection, masks: &Masks) -> Value {
    json!({
        "remote": connection.remote.map(|address| address.to_string()),
        "reused": connection.reused,
        "proxy": connection.proxy.as_deref().map(|proxy| masks.text(proxy)),
        "tls": connection.tls,
    })
}

pub fn script_error(error: &ScriptError) -> Value {
    json!({"name": error.name, "message": error.message, "stack": error.stack})
}

fn phase(phase: Phase) -> &'static str {
    match phase {
        Phase::PreRequest => "prerequest",
        Phase::Test => "test",
    }
}

fn level_name(level: LogLevel) -> &'static str {
    match level {
        LogLevel::Log => "log",
        LogLevel::Info => "info",
        LogLevel::Warn => "warn",
        LogLevel::Error => "error",
        LogLevel::Debug => "debug",
    }
}

#[cfg(test)]
mod tests {
    use s1post_runner::Redactor;

    use super::*;
    use crate::sample;

    fn views(longest: Option<usize>) -> Vec<Value> {
        let masks = Masks::new(Redactor::new());
        masks.learn(&sample::scopes());
        sample::records()
            .iter()
            .map(|record| item(record, &masks, longest))
            .collect()
    }

    #[test]
    fn tells_everything_about_a_request() {
        let views = views(None);
        let show = &views[1];
        assert_eq!(show["parents"], json!(["Cửa hàng", "Đơn hàng"]));
        assert_eq!(show["startedAt"], "2025-01-02T03:04:06.000Z");
        assert_eq!(show["result"], "failed");
        assert_eq!(
            show["tests"][0],
            json!({
                "name": "trả về <200>",
                "status": "failed",
                "owner": "Xem đơn",
                "phase": "test",
                "error": {
                    "name": "AssertionError",
                    "message": "expected 404 to equal 200",
                    "stack": "AssertionError: expected 404 to equal 200\n    at Đơn hàng/test:3:5"
                }
            })
        );
        assert_eq!(show["scriptErrors"][0]["owner"], "Đơn hàng");
        let hop = &show["traffic"][0]["hops"][1];
        assert_eq!(hop["response"]["status"], 404);
        assert_eq!(hop["response"]["body"], json!({"text": "<không thấy>"}));
        assert_eq!(
            hop["timings"],
            json!({"dns": 1.0, "tcp": 2.0, "send": 1.0, "wait": 7.0, "download": 1.0, "total": 12.0})
        );
        assert_eq!(show["traffic"][1]["source"], "script");

        assert_eq!(
            views[2]["error"],
            "server đóng kết nối trước khi trả lời xong"
        );
        assert_eq!(views[2]["traffic"][0]["error"]["code"], "ECONNRESET");
        assert_eq!(views[2]["traffic"][0]["hops"][0]["response"], Value::Null);
        assert_eq!(views[3]["result"], "skipped");
    }

    #[test]
    fn secrets_are_masked_everywhere() {
        let login = &views(None)[0];
        assert!(!login.to_string().contains(sample::SECRET));
        let hop = &login["traffic"][0]["hops"][0];
        assert_eq!(
            hop["request"]["headers"][2],
            json!(["Authorization", "Bearer ****"])
        );
        assert_eq!(
            hop["request"]["body"],
            json!([{"text": "{\"key\":\"****\"}"}])
        );
        assert_eq!(login["console"][0]["text"], "token là {\"t\":\"****\"} 1");
    }

    #[test]
    fn a_secret_at_the_cut_is_still_hidden() {
        let masks = Masks::new(Redactor::new());
        masks.learn(&sample::scopes());
        let body = format!("abc{}", sample::SECRET);
        let view = content(body.as_bytes(), None, &masks, Some(6));
        assert_eq!(view["text"], "abc***");
    }

    #[test]
    fn a_run_is_summed_up() {
        let masks = Masks::new(Redactor::new());
        assert_eq!(
            run(&sample::run_record(), &masks),
            json!({
                "name": "Cửa hàng",
                "environment": "dev",
                "startedAt": "2025-01-02T03:04:05.000Z",
                "elapsed": 150.0,
                "end": "completed",
                "cutOff": null,
                "failures": 3,
                "requests": 4,
                "requestsFailed": 1,
                "requestsSkipped": 1,
                "tests": 2,
                "testsFailed": 1,
                "testsSkipped": 1,
                "scriptErrors": 1,
                "received": 290,
            })
        );
        for (end, code) in [
            (Some(RunEnd::StoppedOnFailure), "stoppedOnFailure"),
            (Some(RunEnd::TimedOut), "timedOut"),
            (None, "interrupted"),
        ] {
            let record = RunRecord {
                end,
                ..sample::run_record()
            };
            assert_eq!(run(&record, &masks)["end"], code);
        }
    }

    #[test]
    fn long_bodies_can_be_cut() {
        let masks = Masks::new(Redactor::new());
        assert_eq!(
            content("ăăă".as_bytes(), None, &masks, Some(3)),
            json!({"text": "ă", "cut": 4})
        );
        assert_eq!(
            content(&[0, 1, 2, 3, 4], None, &masks, Some(4)),
            json!({"base64": "AAEC", "cut": 2})
        );
        assert_eq!(
            content(&[0, 1], None, &masks, Some(2)),
            json!({"base64": "AAE="})
        );
    }

    #[test]
    fn a_preview_carries_the_request() {
        let info = sample::info("i", &[], "Thử");
        let outcome = ItemOutcome::Preview(Box::new(sample::preview()));
        let record = ItemRecord {
            report: sample::report(&info, 0, Value::Null, outcome).into(),
            console: vec![],
            traffic: vec![],
        };
        let view = item(&record, &Masks::new(Redactor::new()), None);
        assert_eq!(view["result"], "preview");
        assert_eq!(
            view["preview"],
            json!({
                "method": "POST",
                "url": "http://shop.test/a?x=1",
                "headers": [["Content-Type", "application/json"]],
                "body": [{"text": "{\"a\":1}"}],
            })
        );
    }

    #[test]
    fn a_body_in_another_charset_is_still_text() {
        let mut hop = sample::hop("GET http://shop.test/a", "", 200, "", 0, 10);
        let answer = hop.response.as_mut().unwrap();
        answer
            .headers
            .set("Content-Type", "text/plain; charset=iso-8859-1");
        answer.body = b"c\xe0".to_vec().into();
        let view = super::hop(&hop, &Masks::new(Redactor::new()), None);
        assert_eq!(view["response"]["body"], json!({"text": "cà"}));
    }
}
