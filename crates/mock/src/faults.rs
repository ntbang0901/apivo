//! Deliberate failures: slowness, overload, errors, dropped connections.

use std::{
    collections::{HashMap, VecDeque},
    time::{Duration, Instant},
};

use percent_encoding::percent_decode_str;
use rand::RngExt;
use s1post_store::{FaultEnd, MockFaults};

use crate::answer::Incoming;

const WINDOW: Duration = Duration::from_secs(60);
/// A header setting the delay of one call, at most three minutes.
const LONGEST_DELAY: u64 = 180_000;
const CHAOS: [u16; 4] = [500, 502, 503, 504];

/// Counters of one run. Switching scenario restarts them.
#[derive(Debug, Default)]
pub(crate) struct Gate {
    recent: VecDeque<Instant>,
    seen: HashMap<String, u32>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Judged {
    pub delay: Duration,
    /// How many seconds to wait, when rejected for calling too often.
    pub retry_after: Option<u64>,
    /// A status replacing the example's.
    pub status: Option<u16>,
    pub end: Option<FaultEnd>,
    pub label: Option<String>,
}

/// `*` stands for any piece of text.
fn matches(pattern: &str, text: &str) -> bool {
    let mut pieces = pattern.split('*');
    let Some(mut rest) = pieces.next().and_then(|first| text.strip_prefix(first)) else {
        return false;
    };
    let mut pieces: Vec<&str> = pieces.collect();
    let Some(last) = pieces.pop() else {
        return rest.is_empty();
    };
    for piece in pieces {
        match rest.split_once(piece) {
            Some((_, after)) => rest = after,
            None => return false,
        }
    }
    rest.ends_with(last)
}

/// A blank line is left over from the input field, not an address.
fn applies(only: &[String], method: &str, path: &str) -> bool {
    let mut patterns = only
        .iter()
        .map(|line| line.trim())
        .filter(|line| !line.is_empty());
    let Some(first) = patterns.next() else {
        return true;
    };
    // The author types `/đơn hàng`, while the call carries `/%C4%91%C6%A1n%20h%C3%A0ng`.
    let decoded = |text: &str| percent_decode_str(text).decode_utf8_lossy().into_owned();
    let path = decoded(path);
    std::iter::once(first).chain(patterns).any(|line| {
        let (wanted, pattern) = match line.split_once(' ') {
            // A path may contain spaces too.
            Some((word, rest)) if !word.contains('/') => (Some(word), rest.trim()),
            _ => (None, line),
        };
        wanted.is_none_or(|wanted| wanted.eq_ignore_ascii_case(method))
            && matches(&decoded(pattern), &path)
    })
}

impl Gate {
    pub fn judge(&mut self, faults: &MockFaults, call: &Incoming, now: Instant) -> Judged {
        let mut judged = Judged::default();
        let asked = call
            .header("x-mock-response-delay")
            .and_then(|text| text.trim().parse::<u64>().ok())
            .filter(|millis| (1..=LONGEST_DELAY).contains(millis));
        let applies = applies(&faults.only, &call.method, &call.path);
        if applies && let Some(limit) = faults.per_minute {
            while self.recent.front().is_some_and(|at| now - *at >= WINDOW) {
                self.recent.pop_front();
            }
            if self.recent.len() >= limit as usize {
                let free = self
                    .recent
                    .front()
                    .map_or(WINDOW, |at| WINDOW - (now - *at));
                judged.retry_after = Some(free.as_millis().div_ceil(1000).max(1) as u64);
                judged.label = Some(match limit {
                    1 => "over the limit of 1 call per minute".into(),
                    _ => format!("over the limit of {limit} calls per minute"),
                });
                return judged;
            }
            self.recent.push_back(now);
        }
        let fixed = faults.delay_ms.map(u64::from).unwrap_or_default();
        let longest = faults
            .delay_max_ms
            .map(u64::from)
            .filter(|max| *max > fixed);
        let configured = match longest {
            _ if !applies => 0,
            Some(max) => rand::rng().random_range(fixed..=max),
            None => fixed,
        };
        judged.delay = Duration::from_millis(asked.unwrap_or(configured));
        if !applies {
            return judged;
        }

        let mut selected = false;
        if let Some(first) = faults.fail_first {
            let address = format!("{} {}", call.method, call.path);
            let count = self.seen.entry(address).or_default();
            *count = count.saturating_add(1);
            if *count <= first {
                selected = true;
                // With only an end set, the chosen call drops its connection and keeps its status.
                judged.status = faults.status.or(faults.end.is_none().then_some(503));
                judged.label = Some(match first {
                    1 => "the first call fails".into(),
                    _ => format!("the first {first} calls fail"),
                });
            }
        } else if let Some(status) = faults.status {
            judged.status = Some(status);
            judged.label = Some(format!("always returns {status}"));
        }
        if let Some(percent) = faults.chaos_percent.filter(|percent| *percent > 0)
            && !selected
            && rand::rng().random_range(0..100) < percent
        {
            selected = true;
            judged.status = Some(CHAOS[rand::rng().random_range(0..CHAOS.len())]);
            judged.label = Some(format!("random errors {percent}%"));
        }
        let is_selective = faults.fail_first.is_some() || faults.chaos_percent.is_some();
        if let Some(end) = faults.end
            && (selected || !is_selective)
        {
            judged.end = Some(end);
            judged.label = Some(
                match end {
                    FaultEnd::Close => "close the connection",
                    FaultEnd::Hang => "never answer",
                    FaultEnd::Cut => "send half the body and close",
                }
                .into(),
            );
        }
        judged
    }
}

#[cfg(test)]
mod tests {
    use super::applies;

    #[test]
    fn blank_lines_do_not_switch_the_faults_off() {
        let lines = |all: &[&str]| {
            all.iter()
                .map(|line| (*line).to_owned())
                .collect::<Vec<_>>()
        };
        assert!(applies(&lines(&["", "  "]), "GET", "/orders"));
        assert!(applies(&lines(&["", "GET /orders"]), "GET", "/orders"));
        assert!(!applies(&lines(&["", "POST /orders"]), "GET", "/orders"));
    }
}
