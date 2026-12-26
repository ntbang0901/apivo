//! File HAR 1.2, mở được trong tab Network của trình duyệt và nhiều công cụ khác.

use std::io::Write;

use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use url::form_urlencoded;

use super::{One, Source, Written, iso};
use crate::domain::request::report::{HopView, Pair};

pub(super) fn write(source: &Source<'_>, out: &mut impl Write) -> Written {
    let creator = json!({"name": "s1post", "version": env!("CARGO_PKG_VERSION")});
    write!(
        out,
        "{{\"log\":{{\"version\":\"1.2\",\"creator\":{creator},\"pages\":[],\"entries\":["
    )?;
    let mut first = true;
    source.each(|one| {
        for entry in entries(&one) {
            if !std::mem::take(&mut first) {
                out.write_all(b",")?;
            }
            out.write_all(b"\n")?;
            serde_json::to_writer(&mut *out, &entry)?;
        }
        Ok(())
    })?;
    out.write_all(b"\n]}}\n")?;
    Ok(())
}

fn entries(one: &One<'_>) -> Vec<Value> {
    let report = &one.detail.report;
    let path = one.info.path.get(1..).unwrap_or_default();
    let place = [path, std::slice::from_ref(&one.info.name)].concat();
    let place = place.join(" / ");
    let error = report.error.as_ref().map(|error| error.message.as_str());
    let last = report.hops.len().saturating_sub(1);
    let hops = report.hops.iter().enumerate();
    hops.map(|(at, hop)| {
        // Chỉ body của lượt cuối được giữ.
        let body = one.body.as_deref().filter(|_| at == last);
        let mut entry = entry(
            hop,
            body,
            report.response.as_ref().map_or("", |r| &r.mime),
            error,
        );
        entry["comment"] = place.as_str().into();
        entry
    })
    .collect()
}

fn entry(hop: &HopView, body: Option<&[u8]>, mime: &str, error: Option<&str>) -> Value {
    let query = hop.url.split_once('?').map_or("", |(_, query)| query);
    let query = query.split('#').next().unwrap_or_default();
    let pairs = form_urlencoded::parse(query.as_bytes());
    let mut sent = json!({
        "method": hop.method,
        "url": hop.url,
        "httpVersion": hop.version,
        "cookies": [],
        "headers": headers(&hop.headers),
        "queryString": pairs
            .map(|(name, value)| json!({"name": name, "value": value}))
            .collect::<Vec<_>>(),
        "headersSize": hop.header_bytes,
        "bodySize": hop.body_bytes,
    });
    if let Some(text) = hop.body.text.as_ref().filter(|text| !text.is_empty()) {
        sent["postData"] = json!({
            "mimeType": find(&hop.headers, "content-type").unwrap_or_default(),
            "text": text,
        });
    }
    let spent = &hop.timings;
    // Trong HAR, "connect" đã gồm cả "ssl", và -1 nghĩa là bước đó không xảy ra.
    let connect = match (spent.tcp, spent.tls) {
        (None, None) => None,
        (tcp, tls) => Some(tcp.unwrap_or_default() + tls.unwrap_or_default()),
    };
    let known = [spent.dns, connect].into_iter().flatten().sum::<f64>();
    let mut entry = json!({
        "startedDateTime": iso(spent.started_at),
        // Chuẩn đòi "time" bằng đúng tổng các bước.
        "time": known + spent.send + spent.wait + spent.download,
        "request": sent,
        "response": response(hop, body, mime, error),
        "cache": {},
        "timings": {
            "blocked": -1,
            "dns": spent.dns.unwrap_or(-1.0),
            "connect": connect.unwrap_or(-1.0),
            "ssl": spent.tls.unwrap_or(-1.0),
            "send": spent.send,
            "wait": spent.wait,
            "receive": spent.download,
        },
    });
    let remote = hop
        .connection
        .as_ref()
        .and_then(|link| link.remote.as_deref());
    if let Some((address, port)) = remote.and_then(|remote| remote.rsplit_once(':')) {
        entry["serverIPAddress"] = address.trim_matches(['[', ']']).into();
        entry["connection"] = port.into();
    }
    entry
}

fn response(hop: &HopView, body: Option<&[u8]>, mime: &str, error: Option<&str>) -> Value {
    let Some(response) = &hop.response else {
        // Chrome cũng ghi request không có câu trả lời theo cách này.
        return json!({
            "status": 0, "statusText": "", "httpVersion": "", "cookies": [], "headers": [],
            "content": {"size": 0, "mimeType": "x-unknown"},
            "redirectURL": "", "headersSize": -1, "bodySize": -1, "_error": error,
        });
    };
    let mime = Some(mime).filter(|mime| !mime.is_empty());
    let mut content = json!({
        "size": response.body.bytes,
        "mimeType": mime.unwrap_or("application/octet-stream"),
    });
    match body.map(std::str::from_utf8) {
        Some(Ok(text)) => content["text"] = text.into(),
        Some(Err(_)) => {
            content["text"] = STANDARD.encode(body.unwrap_or_default()).into();
            content["encoding"] = "base64".into();
        }
        None if response.body.bytes > 0 => content["comment"] = "không được giữ lại".into(),
        None => {}
    }
    json!({
        "status": response.status,
        "statusText": response.reason,
        "httpVersion": response.version,
        "cookies": [],
        "headers": headers(&response.headers),
        "content": content,
        "redirectURL": find(&response.headers, "location").unwrap_or_default(),
        "headersSize": response.header_bytes,
        "bodySize": response.body_bytes,
    })
}

fn find<'a>(pairs: &'a [Pair], name: &str) -> Option<&'a str> {
    let found = pairs
        .iter()
        .find(|pair| pair.name.eq_ignore_ascii_case(name));
    found.map(|pair| pair.value.as_str())
}

fn headers(pairs: &[Pair]) -> Vec<Value> {
    let pairs = pairs.iter();
    pairs
        .map(|pair| json!({"name": pair.name, "value": pair.value}))
        .collect()
}
