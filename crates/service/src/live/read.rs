//! Reads message logs: filter, page, read one message, save to file. Vault values are masked here.

use std::{
    borrow::Cow,
    collections::VecDeque,
    time::{Duration, UNIX_EPOCH},
};

use base64::{Engine, engine::general_purpose::STANDARD};
use bytes::Bytes;
use s1post_inspect::payload::{PayloadKind, Shown, show_as};
use s1post_runner::{MASK, Redactor};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use ts_rs::TS;

use super::{Held, Log, Message, Side};
use crate::space::lock;

/// Leading characters of content on one row.
const PREVIEW: usize = 400;
/// Mask this much before cutting, so a value across the cut does not show its first half.
const WINDOW: usize = 16 * 1024;
const PAGE: u64 = 1000;
const REMEMBERED: usize = 4;
const GONE: &str = "this message was dropped to make room";
/// Non-text bytes cannot be masked piece by piece.
const COVERED: &str = "**** this binary message holds a value from the vault and is not shown";

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "MessageFilter", optional_fields)]
pub(crate) struct Filter {
    pub side: Option<Side>,
    /// Only these labels.
    pub labels: Option<Vec<String>>,
    pub hidden_labels: Option<Vec<String>>,
    /// Search labels, tags and content, ignoring case.
    pub text: Option<String>,
}

impl Filter {
    fn keeps_all(&self) -> bool {
        self.side.is_none()
            && self.labels.is_none()
            && self.hidden_labels.as_ref().is_none_or(Vec::is_empty)
            && self.text.as_deref().is_none_or(str::is_empty)
    }

    /// `needle` is `text` lowercased.
    fn accepts(&self, message: &Message, needle: &str) -> bool {
        let listed = |labels: &[String]| labels.contains(&message.label);
        let found = |text: &str| text.to_lowercase().contains(needle);
        self.side.is_none_or(|side| side == message.side)
            && self.labels.as_deref().is_none_or(listed)
            && !self.hidden_labels.as_deref().is_some_and(listed)
            && (needle.is_empty()
                || found(&message.label)
                || message
                    .tags
                    .iter()
                    .any(|(key, value)| found(key) || found(value))
                || found(&String::from_utf8_lossy(&message.data)))
    }
}

/// Messages matching a filter, only examining those new since last asked.
pub(super) struct Matched {
    filter: Filter,
    seqs: VecDeque<u64>,
    /// Matching messages dropped to make room.
    base: u64,
    /// Examined up to this message.
    seen: u64,
}

impl Matched {
    pub fn forget(&mut self, seq: u64) {
        if self.seqs.front() == Some(&seq) {
            self.seqs.pop_front();
            self.base += 1;
        }
    }

    fn update(&mut self, held: &Held) {
        let needle = self
            .filter
            .text
            .as_deref()
            .unwrap_or_default()
            .to_lowercase();
        let from = held.index(self.seen + 1).min(held.messages.len());
        for message in held.messages.range(from..) {
            if self.filter.accepts(message, &needle) {
                self.seqs.push_back(message.seq);
            }
            self.seen = message.seq;
        }
    }
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MessageRow {
    pub seq: u64,
    /// Unix milliseconds.
    pub at: i64,
    pub side: Side,
    pub label: String,
    pub tags: Vec<(String, String)>,
    pub kind: PayloadKind,
    pub preview: String,
    /// Bytes of the whole content.
    pub size: u64,
    pub state: String,
    pub pair: Option<u64>,
}

/// Positions count from the session's first matching message, the oldest being 0, so a message's
/// position does not change as messages arrive or are dropped.
#[derive(Debug, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MessagePage {
    /// Held messages within the asked positions, in position order.
    pub rows: Vec<MessageRow>,
    /// The position right after the newest match.
    pub total: u64,
    /// Matches dropped, which is also the position of the oldest held match.
    pub base: u64,
    /// Messages of the session dropped, matching or not.
    pub dropped: u64,
    /// Sequence number of the oldest held message.
    pub oldest: Option<u64>,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MessageText {
    #[serde(flatten)]
    #[ts(flatten)]
    pub content: Shown,
    /// Milliseconds since the previous message of the session.
    pub since_previous: Option<i64>,
}

impl Log {
    pub fn page(&self, filter: &Filter, from: u64, count: u64) -> MessagePage {
        let vaulted = lock(&self.0.vaulted).clone();
        let mut inner = lock(&self.0.inner);
        let inner = &mut *inner;
        let held = &inner.held;
        let kept = (!filter.keeps_all()).then(|| {
            let known = inner.filters.iter().position(|one| one.filter == *filter);
            let mut matched = match known {
                Some(at) => inner.filters.remove(at),
                None => Matched {
                    filter: filter.clone(),
                    seqs: VecDeque::new(),
                    base: 0,
                    seen: 0,
                },
            };
            matched.update(held);
            inner.filters.push(matched);
            if inner.filters.len() > REMEMBERED {
                inner.filters.remove(0);
            }
            &inner.filters[inner.filters.len() - 1]
        });
        let (base, length) = match kept {
            Some(matched) => (matched.base, matched.seqs.len()),
            None => (held.dropped, held.messages.len()),
        };
        let total = base + length as u64;
        let end = from.saturating_add(count.min(PAGE)).min(total);
        let rows = (from.max(base)..end).filter_map(|position| {
            let index = usize::try_from(position - base).ok()?;
            let message = match kept {
                Some(matched) => held.get(*matched.seqs.get(index)?),
                None => held.messages.get(index),
            };
            message.map(|message| row(&vaulted, message))
        });
        MessagePage {
            rows: rows.collect(),
            total,
            base,
            dropped: held.dropped,
            oldest: held.messages.front().map(|message| message.seq),
        }
    }

    /// One message, at most its first `limit` bytes.
    pub fn get(&self, seq: u64, limit: usize) -> Result<MessageText, &'static str> {
        let vaulted = lock(&self.0.vaulted).clone();
        let inner = lock(&self.0.inner);
        let held = &inner.held;
        let message = held.get(seq).ok_or(GONE)?.clone();
        let previous = seq.checked_sub(1).and_then(|seq| held.get(seq));
        let since_previous = previous.map(|previous| message.at - previous.at);
        drop(inner);
        let content = match covered(&vaulted, &message.data) {
            Some(data) => Shown {
                size: message.data.len(),
                ..show_as(message.kind, &data, limit)
            },
            None => Shown {
                kind: PayloadKind::Text,
                text: COVERED.into(),
                cut: false,
                size: message.data.len(),
            },
        };
        Ok(MessageText {
            content,
            since_previous,
        })
    }

    /// File content when saving: one message byte for byte, or one JSON line per match.
    pub fn export(&self, seq: Option<u64>, filter: &Filter) -> Result<Vec<u8>, &'static str> {
        let vaulted = lock(&self.0.vaulted).clone();
        let inner = lock(&self.0.inner);
        if let Some(seq) = seq {
            let data = inner.held.get(seq).ok_or(GONE)?.data.clone();
            drop(inner);
            let covered = covered(&vaulted, &data).map(Vec::from);
            return covered.ok_or(
                "this message holds a vault value in binary form, so the app does not write it to a file",
            );
        }
        let needle = filter.text.as_deref().unwrap_or_default().to_lowercase();
        let wanted = inner.held.messages.iter();
        let wanted: Vec<_> = wanted
            .filter(|message| filter.accepts(message, &needle))
            .cloned()
            .collect();
        drop(inner);
        let lines = wanted.iter().map(|message| line(&vaulted, message) + "\n");
        Ok(lines.collect::<String>().into_bytes())
    }
}

fn masked(vaulted: &Redactor, text: &str) -> String {
    vaulted.known(text).into_owned()
}

fn masked_tags(vaulted: &Redactor, tags: &[(String, String)]) -> Vec<(String, String)> {
    let shown = |(key, value): &(String, String)| (masked(vaulted, key), masked(vaulted, value));
    tags.iter().map(shown).collect()
}

/// Masked content. `None` for non-text bytes holding a vault value.
fn covered(vaulted: &Redactor, data: &Bytes) -> Option<Bytes> {
    match std::str::from_utf8(data) {
        Ok(text) => Some(match vaulted.known(text) {
            Cow::Borrowed(_) => data.clone(),
            Cow::Owned(shown) => shown.into(),
        }),
        Err(_) => (!vaulted.is_in(data)).then(|| data.clone()),
    }
}

fn row(vaulted: &Redactor, message: &Message) -> MessageRow {
    let head = &message.data[..message.data.len().min(WINDOW)];
    let preview = match std::str::from_utf8(&message.data) {
        Ok(text) => masked(vaulted, &text[..text.floor_char_boundary(head.len())]),
        Err(_) if vaulted.is_in(&message.data) => MASK.to_owned(),
        Err(_) => show_as(message.kind, head, PREVIEW).text,
    };
    MessageRow {
        seq: message.seq,
        at: message.at,
        side: message.side,
        label: masked(vaulted, &message.label),
        tags: masked_tags(vaulted, &message.tags),
        kind: message.kind,
        preview: preview.chars().take(PREVIEW).collect(),
        size: message.data.len() as u64,
        state: masked(vaulted, &message.state),
        pair: message.pair,
    }
}

fn line(vaulted: &Redactor, message: &Message) -> String {
    let since = Duration::from_millis(u64::try_from(message.at).unwrap_or_default());
    let mut line = Map::new();
    let mut put = |key: &str, value: Value| line.insert(key.to_owned(), value);
    put("seq", message.seq.into());
    put("time", s1post_report::iso(UNIX_EPOCH + since).into());
    put("side", json!(message.side));
    if !message.label.is_empty() {
        put("label", masked(vaulted, &message.label).into());
    }
    if !message.tags.is_empty() {
        put("tags", json!(masked_tags(vaulted, &message.tags)));
    }
    put("type", json!(message.kind));
    match (
        std::str::from_utf8(&message.data),
        covered(vaulted, &message.data),
    ) {
        (_, None) => put("text", COVERED.into()),
        (Ok(_), Some(data)) => put("text", String::from_utf8_lossy(&data).into()),
        (Err(_), Some(data)) => put("base64", STANDARD.encode(data).into()),
    };
    if !message.state.is_empty() {
        put("state", masked(vaulted, &message.state).into());
    }
    if let Some(pair) = message.pair {
        put("pair", pair.into());
    }
    Value::Object(line).to_string()
}
