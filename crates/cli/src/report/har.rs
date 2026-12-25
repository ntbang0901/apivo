//! File HAR 1.2, mở được trong tab Network của trình duyệt và nhiều công cụ khác.

use std::time::Duration;

use base64::{Engine, engine::general_purpose::STANDARD};
use s1post_core::{Headers, Hop, Response};
use s1post_runner::{hops, reason_phrase};
use serde_json::{Value, json};
use url::form_urlencoded;

use super::{RunRecord, terminal::sent_text};
use crate::{
    clock::{iso, millis},
    ledger::place,
    masks::Masks,
    text::decode,
};

pub fn write(runs: &[RunRecord], masks: &Masks) -> Value {
    let mut entries = vec![];
    for record in runs.iter().flat_map(|run| &run.results.items) {
        let place = masks.text(&place(&record.report.item));
        for (_, result) in &record.traffic {
            let error = result.as_ref().err().map(|e| masks.text(&e.to_string()));
            entries.extend(hops(result).into_iter().map(|hop| {
                let mut entry = entry(hop, error.as_deref(), masks);
                entry["comment"] = place.as_str().into();
                entry
            }));
        }
    }
    json!({
        "log": {
            "version": "1.2",
            "creator": {"name": "s1post", "version": env!("CARGO_PKG_VERSION")},
            "pages": [],
            "entries": entries,
        }
    })
}

fn entry(hop: &Hop, error: Option<&str>, masks: &Masks) -> Value {
    let request = &hop.request;
    let url = masks.url(&request.url.to_string());
    let query = request.url.query.as_deref().unwrap_or_default();
    let pairs = form_urlencoded::parse(query.as_bytes()).map(
        |(name, value)| json!({"name": masks.text(&name), "value": masks.field(&name, &value)}),
    );
    let mut sent = json!({
        "method": masks.text(&request.method),
        "url": url,
        "httpVersion": request.version.to_string(),
        "cookies": [],
        "headers": headers(&request.headers, masks),
        "queryString": pairs.collect::<Vec<_>>(),
        "headersSize": request.header_bytes,
        "bodySize": request.body_bytes,
    });
    if !request.body.is_empty() {
        sent["postData"] = json!({
            "mimeType": masks.text(request.headers.get("Content-Type").unwrap_or_default()),
            "text": masks.body(&sent_text(&request.body)),
        });
    }

    let spent = &hop.timings;
    // Trong HAR, "connect" đã gồm cả "ssl", và -1 nghĩa là bước đó không xảy ra.
    let optional = |time: Option<Duration>| time.map_or(-1.0, millis);
    let connect = match (spent.tcp, spent.tls) {
        (None, None) => None,
        (tcp, tls) => Some(tcp.unwrap_or_default() + tls.unwrap_or_default()),
    };
    let steps = [
        spent.dns,
        connect,
        Some(spent.send),
        Some(spent.wait),
        Some(spent.download),
    ];
    let known: Duration = steps.into_iter().flatten().sum();
    let mut entry = json!({
        "startedDateTime": iso(spent.started_at),
        // Chuẩn đòi "time" bằng đúng tổng các bước.
        "time": millis(known),
        "request": sent,
        "response": response(hop.response.as_ref(), error, masks),
        "cache": {},
        "timings": {
            "blocked": -1,
            "dns": optional(spent.dns),
            "connect": optional(connect),
            "ssl": optional(spent.tls),
            "send": millis(spent.send),
            "wait": millis(spent.wait),
            "receive": millis(spent.download),
        },
    });
    if let Some(remote) = hop.connection.as_ref().and_then(|c| c.remote) {
        entry["serverIPAddress"] = remote.ip().to_string().into();
        entry["connection"] = remote.port().to_string().into();
    }
    entry
}

fn response(response: Option<&Response>, error: Option<&str>, masks: &Masks) -> Value {
    let Some(response) = response else {
        // Chrome cũng ghi request không có câu trả lời theo cách này.
        return json!({
            "status": 0,
            "statusText": "",
            "httpVersion": "",
            "cookies": [],
            "headers": [],
            "content": {"size": 0, "mimeType": "x-unknown"},
            "redirectURL": "",
            "headersSize": -1,
            "bodySize": -1,
            "_error": error,
        });
    };
    let kind = response.headers.get("Content-Type");
    let mut content = json!({
        "size": response.body.len(),
        "mimeType": masks.text(kind.unwrap_or("application/octet-stream")),
    });
    match decode(&response.body, kind) {
        Some(text) => content["text"] = masks.body(&text).into(),
        None if !masks.allows(&response.body) => {
            content["comment"] = "có bí mật nên không ghi ra".into();
        }
        None => {
            content["text"] = STANDARD.encode(&response.body).into();
            content["encoding"] = "base64".into();
        }
    }
    let reason = match response.reason.as_str() {
        "" => reason_phrase(response.status),
        reason => reason,
    };
    json!({
        "status": response.status,
        "statusText": masks.text(reason),
        "httpVersion": response.version.to_string(),
        "cookies": [],
        "headers": headers(&response.headers, masks),
        "content": content,
        "redirectURL": masks.url(response.headers.get("Location").unwrap_or_default()),
        "headersSize": response.header_bytes,
        "bodySize": response.body_bytes,
    })
}

fn headers(headers: &Headers, masks: &Masks) -> Value {
    headers
        .iter()
        .map(|header| {
            let [name, value] = masks.header(header);
            json!({"name": name, "value": value})
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use s1post_runner::Redactor;

    use super::*;
    use crate::sample;

    fn entries() -> Vec<Value> {
        let masks = Masks::new(Redactor::new());
        masks.learn(&sample::scopes());
        let har = write(&[sample::run_record()], &masks);
        assert_eq!(har["log"]["version"], "1.2");
        assert!(!har.to_string().contains(sample::SECRET));
        har["log"]["entries"].as_array().unwrap().clone()
    }

    #[test]
    fn every_trip_is_an_entry() {
        let entries = entries();
        let urls: Vec<_> = entries
            .iter()
            .map(|e| e["request"]["url"].as_str().unwrap())
            .collect();
        assert_eq!(
            urls,
            [
                "http://shop.test/login",
                "http://shop.test/a?x=1",
                "http://shop.test/b",
                "http://shop.test/log",
                "http://shop.test/a",
            ]
        );
        assert_eq!(
            entries[1]["request"]["queryString"],
            json!([{"name": "x", "value": "1"}])
        );
        assert_eq!(entries[1]["comment"], "Đơn hàng / Xem đơn");
        assert_eq!(entries[1]["serverIPAddress"], "127.0.0.1");
        assert_eq!(
            entries[0]["request"]["postData"]["mimeType"],
            "application/json"
        );
        assert_eq!(entries[2]["response"]["content"]["text"], "<không thấy>");
        assert_eq!(entries[4]["response"]["status"], 0);
        assert_eq!(
            entries[4]["response"]["_error"],
            "server đóng kết nối trước khi trả lời xong"
        );
    }

    #[test]
    fn time_is_the_sum_of_the_steps() {
        for entry in entries() {
            let timings = entry["timings"].as_object().unwrap();
            let sum: f64 = timings
                .iter()
                .filter(|(name, _)| *name != "ssl")
                .map(|(_, spent)| spent.as_f64().unwrap().max(0.0))
                .sum();
            assert_eq!(entry["time"].as_f64().unwrap(), sum);
            assert_eq!(timings["ssl"], -1.0);
        }
    }
}
