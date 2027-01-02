use apivo_core::APP_NAME;
use apivo_exchange::{Unreadable, xml};

use super::formats;

/// Whether the content is sound but of no format known here.
pub fn is_unrecognized(error: &Unreadable) -> bool {
    error.message.starts_with("unrecognized format.")
}

/// Why no format accepts this content, and what the user should do.
pub fn unknown(bytes: &[u8]) -> Unreadable {
    let text = String::from_utf8_lossy(bytes);
    let start = text.trim_start_matches('\u{feff}').trim_start();
    if start.is_empty() {
        return Unreadable::new("there is nothing in it");
    }
    if start.starts_with(['{', '['])
        && let Err(error) = serde_json::from_str::<serde::de::IgnoredAny>(start)
    {
        let skipped = text[..text.len() - start.len()].matches('\n').count();
        return Unreadable {
            message: "the file is not valid JSON; it may be truncated or edited by hand".into(),
            at: Some((error.line() + skipped, error.column())),
        };
    }
    let head: String = start.chars().take(200).collect::<String>().to_lowercase();
    if head.starts_with("<!doctype html") || head.starts_with("<html") {
        return Unreadable::new(
            "this is a web page, not a data file. Use the direct download URL of the file. If it \
             is a repository page, add .git to the end of the URL",
        );
    }
    let is_part = xml::root(bytes).is_some_and(|(space, name)| {
        space.contains("eviware.com/soapui") && name != "soapui-project"
    });
    if is_part {
        return Unreadable::new(
            "this is part of a SoapUI or ReadyAPI project saved as folders (composite). Pick the \
                whole project folder",
        );
    }
    let mut names: Vec<&str> = vec![];
    for format in formats() {
        if !names.contains(&format.name()) {
            names.push(format.name());
        }
    }
    Unreadable::new(format!(
        "unrecognized format. {APP_NAME} can read: {}",
        names.join(", ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn broken_json_is_pointed_at_even_after_blank_lines() {
        let error = unknown("\n\n{\n  \"a\": 1,,\n}".as_bytes());
        assert_eq!(error.at, Some((4, 10)));
    }

    #[test]
    fn a_part_of_a_split_soapui_project_asks_for_the_folder() {
        let part = br#"<?xml version="1.0"?><con:testCase name="c" xmlns:con="http://eviware.com/soapui/config"/>"#;
        assert!(unknown(part).message.contains("whole project folder"));
    }

    #[test]
    fn web_pages_and_empty_files_are_named_for_what_they_are() {
        assert!(
            unknown(b" <!DOCTYPE html><html>")
                .message
                .contains("web page")
        );
        assert!(unknown(b" \n").message.contains("nothing in it"));
        assert!(unknown("hello".as_bytes()).message.contains("Postman"));
    }
}
