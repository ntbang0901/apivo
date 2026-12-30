//! Log to stdout, one line of JSON per call. No query, headers, body or IDs from the path. `serve`
//! also keeps the lines in files, for `logs` where nothing collects stdout.

mod files;

use std::{
    collections::VecDeque,
    path::Path,
    sync::{Arc, Mutex, PoisonError},
};

use apivo_wire::ServerProblem;
use serde_json::json;

use crate::clock::utc;

pub use files::read;

const LONGEST: usize = 300;
const KEPT_ERRORS: usize = 20;

type Write = dyn Fn(String) + Send + Sync;

#[derive(Clone)]
pub struct Log {
    write: Arc<Write>,
    errors: Arc<Mutex<VecDeque<ServerProblem>>>,
}

impl Log {
    fn writing(write: impl Fn(String) + Send + Sync + 'static) -> Self {
        Self {
            write: Arc::new(write),
            errors: Arc::default(),
        }
    }

    pub fn stdout() -> Self {
        Self::writing(to_stdout)
    }

    /// Stdout, and files under `data` that are rotated by size.
    pub fn kept_in(data: &Path) -> Self {
        let files = files::Rotating::new(data);
        Self::writing(move |line| {
            files.append(&line);
            to_stdout(line);
        })
    }

    /// Kept in memory, for tests.
    pub fn memory() -> (Self, Arc<Mutex<Vec<String>>>) {
        let lines = Arc::new(Mutex::new(vec![]));
        let kept = lines.clone();
        let log = Self::writing(move |line| {
            kept.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(line);
        });
        (log, lines)
    }

    pub fn line(&self, line: serde_json::Value) {
        (self.write)(line.to_string());
    }

    pub fn call(&self, at: i64, request: &Call) {
        self.line(json!({
            "at": utc(at),
            "requestId": request.id,
            "account": request.account,
            "route": request.route,
            "status": request.status,
            "ms": request.millis,
        }));
    }

    pub fn error(&self, at: i64, request_id: Option<&str>, text: &str) {
        let text = scrub(text);
        let mut errors = self.errors.lock().unwrap_or_else(PoisonError::into_inner);
        errors.truncate(KEPT_ERRORS - 1);
        errors.push_front(ServerProblem {
            at,
            message: text.clone(),
            request: request_id.map(str::to_owned),
        });
        drop(errors);
        self.line(json!({
            "at": utc(at),
            "level": "error",
            "requestId": request_id,
            "error": text,
        }));
    }

    /// The latest errors, newest first.
    pub fn recent(&self) -> Vec<ServerProblem> {
        let errors = self.errors.lock().unwrap_or_else(PoisonError::into_inner);
        errors.iter().cloned().collect()
    }
}

fn to_stdout(line: String) {
    use std::io::Write as _;
    // The server keeps running when whatever reads the log has closed.
    let _ = writeln!(std::io::stdout(), "{line}");
}

pub struct Call<'a> {
    pub id: &'a str,
    pub account: Option<&'a str>,
    pub route: &'a str,
    pub status: u16,
    pub millis: u128,
}

/// An error outside a call, where there is no `Log` at hand.
pub fn problem(text: &str) {
    Log::stdout().error(apivo_local::now(), None, text);
}

/// Error messages often quote the value that caused them, and that value may be user data. Same as
/// the app's `diary::scrub`.
pub fn scrub(text: &str) -> String {
    let words: Vec<String> = text.split(' ').map(without_path).collect();
    let text = without_quotes(&words.join(" "));
    match text.char_indices().nth(LONGEST) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

fn without_path(word: &str) -> String {
    let Some((scheme, rest)) = word.split_once("://") else {
        return word.into();
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let hidden = host.len() < rest.len();
    let host = host.rsplit('@').next().unwrap_or_default();
    format!("{scheme}://{host}{}", if hidden { "/…" } else { "" })
}

fn without_quotes(text: &str) -> String {
    let mut kept = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(['"', '`', '“']) {
        let open = rest[at..].chars().next().unwrap_or_default();
        let close = if open == '“' { '”' } else { open };
        let inside = &rest[at + open.len_utf8()..];
        kept += &rest[..at];
        kept.push(open);
        kept.push('…');
        let Some(end) = inside.find(close) else {
            return kept;
        };
        kept.push(close);
        rest = &inside[end + close.len_utf8()..];
    }
    kept + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoted_values_and_address_paths_do_not_reach_the_log() {
        let text = scrub("invalid type \"hunter2 bí mật\" at https://a:b@host.test/p?k=v and `x`");
        assert_eq!(text, "invalid type \"…\" at https://host.test/… and `…`");
        assert_eq!(scrub(&"é".repeat(400)).chars().count(), LONGEST + 1);
    }

    #[test]
    fn the_latest_errors_are_kept_without_what_they_quote() {
        let (log, _) = Log::memory();
        for n in 0..30 {
            log.error(n, Some("abc"), &format!("failed {n} on \"secret\""));
        }
        let recent = log.recent();
        assert_eq!(recent.len(), KEPT_ERRORS);
        assert_eq!(recent[0].message, "failed 29 on \"…\"");
    }
}
