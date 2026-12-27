//! Log ra stdout, mỗi lượt gọi một dòng JSON. Không có query, header, thân hay ID trong đường dẫn.

use std::sync::{Arc, Mutex, PoisonError};

use serde_json::json;

use crate::clock::utc;

const LONGEST: usize = 300;

#[derive(Clone)]
pub struct Log(Arc<dyn Fn(String) + Send + Sync>);

impl Log {
    pub fn stdout() -> Self {
        Self(Arc::new(|line| {
            use std::io::Write as _;
            // Đầu nhận log đã đóng thì server vẫn chạy.
            let _ = writeln!(std::io::stdout(), "{line}");
        }))
    }

    /// Giữ lại trong bộ nhớ, cho test.
    pub fn memory() -> (Self, Arc<Mutex<Vec<String>>>) {
        let lines = Arc::new(Mutex::new(vec![]));
        let kept = lines.clone();
        let log = Self(Arc::new(move |line| {
            kept.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(line);
        }));
        (log, lines)
    }

    pub fn line(&self, line: serde_json::Value) {
        (self.0)(line.to_string());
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
        self.line(json!({
            "at": utc(at),
            "level": "error",
            "requestId": request_id,
            "error": scrub(text),
        }));
    }
}

pub struct Call<'a> {
    pub id: &'a str,
    pub account: Option<&'a str>,
    pub route: &'a str,
    pub status: u16,
    pub millis: u128,
}

/// Lỗi ngoài một lượt gọi, chỗ không có `Log` trong tay.
pub fn problem(text: &str) {
    Log::stdout().error(s1post_local::now(), None, text);
}

/// Lời báo lỗi hay trích nguyên giá trị làm nó hỏng, mà giá trị đó có thể là dữ liệu của người dùng.
/// Giống `diary::scrub` của app.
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
        let text = scrub("sai kiểu \"hunter2 bí mật\" ở https://a:b@may.test/p?k=v và `x`");
        assert_eq!(text, "sai kiểu \"…\" ở https://may.test/… và `…`");
        assert_eq!(scrub(&"é".repeat(400)).chars().count(), LONGEST + 1);
    }
}
