//! Error messages for people.

use std::io;

use anyhow::Error;
use s1post_runner::{MASK, Redactor};

/// Joins the causes into one sentence, saying each thing once.
///
/// Errors often repeat what the user just typed, so secrets have to be masked.
pub fn explain(error: &Error) -> String {
    let mut said = String::new();
    for cause in error.chain() {
        let (english, text) = if let Some(error) = cause.downcast_ref::<io::Error>() {
            (error.to_string(), reason(error))
        } else if let Some(error) = cause.downcast_ref::<serde_json::Error>() {
            let place = format!(
                "invalid at line {}, column {}",
                error.line(),
                error.column()
            );
            (error.to_string(), place)
        } else {
            (String::new(), cause.to_string())
        };
        if !english.is_empty() {
            said = said.replace(&english, &text);
        }
        if !said.contains(&text) {
            let gap = if said.is_empty() { "" } else { ": " };
            said += &format!("{gap}{text}");
        }
    }
    hide(&said)
}

/// Masks what looks like a secret, for when there is no longer, or not yet, the run's redactor.
pub fn hide(text: &str) -> String {
    Redactor::new().text(text).into_owned()
}

/// Repeats what was mistyped, unless it looks like a key typed in the wrong place.
pub fn typed(text: &str) -> &str {
    if Redactor::looks_like_key(text) {
        MASK
    } else {
        text
    }
}

pub fn reason(error: &io::Error) -> String {
    use io::ErrorKind as Kind;
    let text = match error.kind() {
        Kind::NotFound => "no such file",
        Kind::PermissionDenied => "permission denied",
        Kind::IsADirectory => "this is a folder",
        Kind::NotADirectory => "the path goes through a file, not a folder",
        Kind::ReadOnlyFilesystem => "the disk is read-only",
        Kind::StorageFull => "the disk is full",
        Kind::ConnectionRefused => "connection refused",
        Kind::ConnectionReset => "connection reset",
        Kind::TimedOut => "timed out",
        _ => return error.to_string(),
    };
    text.to_owned()
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, anyhow};

    use super::*;

    #[test]
    fn each_reason_is_said_once_in_plain_words() {
        let missing = io::Error::from_raw_os_error(2);
        let copied = format!("cannot read a: {missing}");
        let error = Err::<(), _>(missing).context(copied).unwrap_err();
        assert_eq!(explain(&error), "cannot read a: no such file");

        let broken = serde_json::from_str::<i32>("[").unwrap_err();
        let error = Err::<(), _>(broken).context("a.json").unwrap_err();
        assert_eq!(explain(&error), "a.json: invalid at line 1, column 0");
        assert_eq!(explain(&anyhow!("x").context("y")), "y: x");
    }

    #[test]
    fn what_the_user_typed_is_not_repeated_when_secret() {
        let error = anyhow!("cannot read http://an:pw@h/c.json?apikey=abc");
        assert_eq!(
            explain(&error),
            "cannot read http://an:****@h/c.json?apikey=****"
        );
    }
}
