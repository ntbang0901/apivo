use std::time::Duration;

use super::{ChangeKind, Diff, Form, Rules, lines::matches_hidden, texts};

/// Written in the ignore list to skip the status code.
pub(super) const STATUS: &str = "status";

pub(super) fn header_in(ignored: &str) -> Option<&str> {
    ignored.trim().strip_prefix("header:").map(str::trim)
}

/// Headers that change on every send, or follow something already compared.
const FLEETING: [&str; 25] = [
    "age",
    "alt-svc",
    "cf-ray",
    "connection",
    "content-encoding",
    "content-length",
    "date",
    "etag",
    "expires",
    "keep-alive",
    "last-modified",
    "nel",
    "report-to",
    "server-timing",
    "set-cookie",
    "traceparent",
    "tracestate",
    "transfer-encoding",
    "via",
    "x-amz-cf-id",
    "x-amzn-requestid",
    "x-amzn-trace-id",
    "x-correlation-id",
    "x-request-id",
    "x-runtime",
];

/// One response to compare.
#[derive(Clone, Debug)]
pub struct Answer<'a> {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Body<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Body<'a> {
    Text(&'a str),
    Bytes(&'a [u8]),
    /// There was one but it is no longer kept.
    Missing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeaderChange {
    pub name: String,
    pub kind: ChangeKind,
    pub left: Option<String>,
    pub right: Option<String>,
    /// Differs but does not count.
    pub ignored: bool,
}

/// Every difference between two responses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answers {
    pub status_changed: bool,
    pub headers: Vec<HeaderChange>,
    pub body: Diff,
    /// Total number of differences, not counting ignored ones.
    pub count: usize,
}

pub fn answers(left: &Answer<'_>, right: &Answer<'_>, rules: &Rules, limit: Duration) -> Answers {
    let is_status_ignored = rules.ignored.iter().any(|text| text.trim() == STATUS);
    let status_changed = left.status != right.status && !is_status_ignored;
    let headers = headers(&left.headers, &right.headers, rules);
    let body = bodies(left.body, right.body, rules, limit);
    let count = usize::from(status_changed)
        + headers.iter().filter(|header| !header.ignored).count()
        + body.count;
    Answers {
        status_changed,
        headers,
        body,
        count,
    }
}

fn bodies(left: Body<'_>, right: Body<'_>, rules: &Rules, limit: Duration) -> Diff {
    let plain = |form, count| Diff {
        form,
        count,
        ..Diff::default()
    };
    match (left, right) {
        (Body::Missing, _) | (_, Body::Missing) => plain(Form::Missing, 0),
        (Body::Text(left), Body::Text(right)) => texts(left, right, rules, limit),
        (left, right) => plain(Form::Bytes, usize::from(left != right)),
    }
}

fn headers(
    left: &[(String, String)],
    right: &[(String, String)],
    rules: &Rules,
) -> Vec<HeaderChange> {
    let (left, right) = (joined(left), joined(right));
    let value = |list: &[(String, String)], name: &str| {
        let found = list
            .iter()
            .find(|(other, _)| other.eq_ignore_ascii_case(name));
        found.map(|(_, value)| value.clone())
    };
    let only_right = right
        .iter()
        .filter(|(name, _)| value(&left, name).is_none());
    left.iter()
        .chain(only_right)
        .filter_map(|(name, _)| {
            let (own, other) = (value(&left, name), value(&right, name));
            let kind = match (&own, &other) {
                (Some(own), Some(other)) if own == other => return None,
                (Some(own), Some(other)) if matches_hidden(own, other, &rules.hidden) => {
                    return None;
                }
                (Some(_), Some(_)) => ChangeKind::Changed,
                (Some(_), None) => ChangeKind::Removed,
                _ => ChangeKind::Added,
            };
            Some(HeaderChange {
                ignored: is_ignored(name, rules),
                name: name.clone(),
                kind,
                left: own,
                right: other,
            })
        })
        .collect()
}

/// Repeated headers are merged into one, in the order received.
fn joined(headers: &[(String, String)]) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = vec![];
    for (name, value) in headers {
        match found
            .iter_mut()
            .find(|(other, _)| other.eq_ignore_ascii_case(name))
        {
            Some((_, all)) => {
                all.push_str(", ");
                all.push_str(value);
            }
            None => found.push((name.clone(), value.clone())),
        }
    }
    found
}

fn is_ignored(name: &str, rules: &Rules) -> bool {
    let is_named =
        |text: &String| header_in(text).is_some_and(|other| other.eq_ignore_ascii_case(name));
    FLEETING.contains(&name.to_ascii_lowercase().as_str()) || rules.ignored.iter().any(is_named)
}
