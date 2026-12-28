//! Error messages often quote the value that broke them, which may be a user's password. The log is
//! meant to be shared, so only the parts that are not the user's are kept.

use std::env;

const LONGEST: usize = 300;
const FRAMES: usize = 12;

/// The error message without quoted text and without anything after the host of each address.
pub(crate) fn scrub(text: &str) -> String {
    let words = text.split(' ').map(without_path).collect::<Vec<_>>();
    let text = without_quotes(&words.join(" "));
    let text = match env::home_dir().and_then(|home| home.into_os_string().into_string().ok()) {
        Some(home) if home.len() > 1 => text.replace(&home, "~"),
        _ => text,
    };
    cut(&text, LONGEST)
}

/// The frames leading to an error in the UI. Lines that are not frames are dropped, since they are
/// the message.
pub(crate) fn frames(stack: &str) -> String {
    let is_frame = |line: &&str| {
        let mut parts = line.trim_end_matches(')').rsplit(':');
        let mut is_number = || parts.next().is_some_and(|part| part.parse::<u32>().is_ok());
        is_number() && is_number()
    };
    let frames = stack.lines().map(str::trim).filter(is_frame);
    let frames = frames.take(FRAMES).map(|line| cut(line, LONGEST));
    frames.collect::<Vec<_>>().join("\n")
}

/// The app's functions in a backtrace. The rest belongs to libraries and runs for hundreds of
/// lines.
pub(super) fn our_functions(trace: &str) -> String {
    let names = trace.lines().filter_map(|line| line.split_once(": "));
    let names = names.map(|(_, name)| without_hash(name.trim()));
    let ours = names.filter(|name| name.contains("s1post") && !name.contains("diary::describe"));
    ours.take(FRAMES).collect::<Vec<_>>().join("\n")
}

fn without_hash(name: &str) -> &str {
    match name.rsplit_once("::h") {
        Some((name, hash)) if hash.len() == 16 => name,
        _ => name,
    }
}

fn without_path(word: &str) -> String {
    let Some((scheme, rest)) = word.split_once("://") else {
        return word.into();
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let rest_is_hidden = host.len() < rest.len();
    let host = host.rsplit('@').next().unwrap_or_default();
    format!(
        "{scheme}://{host}{}",
        if rest_is_hidden { "/…" } else { "" }
    )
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
        let Some(end) = closing(inside, close) else {
            kept.push('…');
            return kept;
        };
        kept += if is_code(&inside[..end]) {
            &inside[..end]
        } else {
            "…"
        };
        kept.push(close);
        rest = &inside[end + close.len_utf8()..];
    }
    kept + rest
}

/// Rust prints a `"` string with `\` before each `"` inside it, but leaves backquoted text as is.
/// That text may itself contain backquotes, so look for the last one.
fn closing(text: &str, quote: char) -> Option<usize> {
    if quote == '`' {
        let first = text.find(quote)?;
        return if is_code(&text[..first]) {
            Some(first)
        } else {
            text.rfind(quote)
        };
    }
    let mut escaped = false;
    text.char_indices().find_map(|(at, letter)| {
        let closes = letter == quote && !escaped;
        escaped = letter == '\\' && !escaped;
        closes.then_some(at)
    })
}

/// Source names Rust often mentions, such as `Result::unwrap()`.
fn is_code(text: &str) -> bool {
    let is_name = |letter: char| letter.is_ascii_alphanumeric() || "_:<>()".contains(letter);
    ["Ok", "Err", "Some", "None"].contains(&text)
        || text.contains("::") && text.chars().all(is_name)
}

fn cut(text: &str, longest: usize) -> String {
    match text.char_indices().nth(longest) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoted_values_are_dropped_and_names_from_the_code_stay() {
        for (text, kept) in [
            (
                "called `Option::unwrap()` on a `None` value",
                "called `Option::unwrap()` on a `None` value",
            ),
            (
                r#"Custom { kind: Other, error: "he said \"abc\" ok" }"#,
                r#"Custom { kind: Other, error: "…" }"#,
            ),
            (
                "byte index 3 is out of bounds of `ab`cd`",
                "byte index 3 is out of bounds of `…`",
            ),
            (
                r#"invalid type: string "bí mật", expected u32"#,
                r#"invalid type: string "…", expected u32"#,
            ),
            ("không có biến “token”", "không có biến “…”"),
            (r#"chưa đóng "abc"#, r#"chưa đóng "…"#),
        ] {
            assert_eq!(scrub(text), kept);
        }
    }

    #[test]
    fn addresses_keep_only_the_machine() {
        assert_eq!(
            scrub("không tới được https://an:mk@a.test:8080/v1/x?key=1 (hết giờ)"),
            "không tới được https://a.test:8080/… (hết giờ)"
        );
        assert_eq!(scrub("https://a.test"), "https://a.test");
        assert_eq!(scrub("https://a.test?key=1"), "https://a.test/…");
    }

    #[test]
    fn the_home_folder_does_not_give_away_a_name() {
        let home = env::home_dir().unwrap();
        let path = home.join("kho/x.yaml").display().to_string();
        assert_eq!(
            scrub(&format!("không đọc được {path}")),
            "không đọc được ~/kho/x.yaml"
        );
    }

    #[test]
    fn a_long_message_is_cut() {
        let text = scrub(&"ớ".repeat(5000));
        assert_eq!(text.chars().count(), LONGEST + 1);
    }

    #[test]
    fn only_lines_that_point_into_the_code_are_frames() {
        let stack = "TypeError: bí mật\n    at draw (http://127.0.0.1:4170/a.js:1:23)\n\
                     g@tauri://localhost/a.js:4:5\n@[native code]\nbí mật khác: 12\n";
        let kept = "at draw (http://127.0.0.1:4170/a.js:1:23)\ng@tauri://localhost/a.js:4:5";
        assert_eq!(frames(stack), kept);
    }

    #[test]
    fn a_backtrace_keeps_only_the_functions_of_the_app() {
        let trace = "   0: std::backtrace::Backtrace::force_capture\n             at /rustc/x.rs:1:2\n\
                        1: s1post_service::diary::describe::h0123456789abcdef\n\
                        2: s1post_service::domain::item::read::h0123456789abcdef\n\
                        3: tokio::runtime::task::raw::poll\n";
        assert_eq!(our_functions(trace), "s1post_service::domain::item::read");
    }
}
