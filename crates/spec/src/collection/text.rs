//! Text meant for people: names and descriptions.

use super::Names;
use crate::model::{Api, Link, Operation};

const LONGEST_NAME: usize = 200;

/// One line, no longer than a name should be.
pub(super) fn one_line(text: &str, most: usize) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let line = words.join(" ");
    if line.chars().count() <= most {
        return line;
    }
    let mut short: String = line.chars().take(most - 1).collect();
    short.truncate(short.trim_end().len());
    short + "…"
}

pub(super) fn name(operation: &Operation, names: Names) -> String {
    let Operation {
        id, summary, path, ..
    } = operation;
    let order: [&str; 3] = match names {
        Names::Summary => [summary, id, path],
        Names::Id => [id, summary, path],
        Names::Address => [path, id, summary],
    };
    let first = order.into_iter().find(|text| !text.trim().is_empty());
    let name = one_line(first.unwrap_or_default(), LONGEST_NAME);
    match operation.is_deprecated {
        true => format!("{name} (deprecated)"),
        false => name,
    }
}

/// Markdown paragraphs separated by a blank line, dropping empty ones.
pub(super) fn paragraphs(parts: &[&str]) -> String {
    let parts: Vec<&str> = parts.iter().map(|part| part.trim()).collect();
    let mut kept: Vec<&str> = vec![];
    for part in parts {
        if !part.is_empty() && !kept.contains(&part) {
            kept.push(part);
        }
    }
    kept.join("\n\n")
}

pub(super) fn link(link: Option<Link>) -> String {
    match link {
        Some(Link { url: "", text }) => text.to_owned(),
        Some(Link { url, text }) => {
            let text = one_line(if text.is_empty() { url } else { text }, LONGEST_NAME);
            // Brackets in text and spaces in an address both break a Markdown link.
            format!("[{}](<{}>)", text.replace(['[', ']'], ""), url.trim())
        }
        None => String::new(),
    }
}

/// Collection description: introduction, external docs, then a line about the version and the API's maintainer.
pub(super) fn about(api: &Api) -> String {
    let version = match api.version.trim() {
        "" => String::new(),
        version if version.starts_with(['v', 'V']) => version.to_owned(),
        version => format!("v{version}"),
    };
    let contact = api.contact.map(|contact| {
        let email = format!("mailto:{}", contact.email);
        let url = match (contact.url, contact.email) {
            ("", "") => "",
            ("", _) => email.as_str(),
            (url, _) => url,
        };
        let text = [contact.name, contact.email]
            .into_iter()
            .find(|text| !text.is_empty());
        let text = text.unwrap_or_default();
        link(Some(Link { url, text }))
    });
    let terms = (!api.terms.is_empty()).then_some(Link {
        url: api.terms,
        text: "",
    });
    let facts = [
        version,
        contact.unwrap_or_default(),
        link(api.license),
        link(terms),
    ];
    let facts: Vec<String> = facts.into_iter().filter(|fact| !fact.is_empty()).collect();
    paragraphs(&[api.description, &link(api.docs), &facts.join(" · ")])
}
