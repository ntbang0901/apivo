use s1post_store::{PartDoc, PartKind};

use super::shell::Input;
use crate::Unreadable;

/// One `-F` value: `name=text`, `name=@file`, with `;type=…;filename=…`.
pub(super) fn part(
    text: &str,
    input: Option<&Input>,
    notes: &mut Vec<String>,
) -> Result<PartDoc, Unreadable> {
    let (name, content) = named(text)?;
    let mut part = PartDoc {
        name,
        ..PartDoc::default()
    };
    let mut rest = content;
    match content.chars().next() {
        Some('@') => {
            part.kind = PartKind::File;
            loop {
                rest = &rest[1..];
                let file = word(&mut rest, &[',', ';']);
                if file == "-" {
                    notes.push(format!(
                        "part \"{}\" takes its content from another command; pick the file again",
                        part.name
                    ));
                } else {
                    part.files.push(file);
                }
                if !rest.starts_with(',') {
                    break;
                }
            }
        }
        Some('<') => {
            rest = &rest[1..];
            match (word(&mut rest, &[';']).as_str(), input) {
                ("-", Some(Input::Text(text))) => part.value = text.clone(),
                (file, _) => notes.push(format!(
                    "part \"{}\" takes its text from file {file}; paste the file's content in",
                    part.name
                )),
            }
        }
        _ => part.value = word(&mut rest, &[';']),
    }
    while let Some(after) = rest.strip_prefix(';') {
        rest = after.trim_start();
        if let Some(kind) = rest.strip_prefix("type=") {
            rest = kind;
            part.content_type = word(&mut rest, &[';']);
            // `type=text/plain;charset=utf-8`: what follows still belongs to the type.
            while let Some(more) = rest.strip_prefix(';').map(str::trim_start) {
                if ["filename=", "headers=", "encoder="]
                    .iter()
                    .any(|name| more.starts_with(name))
                    || !more.contains('=')
                {
                    break;
                }
                rest = more;
                part.content_type += &format!(";{}", word(&mut rest, &[';']));
            }
        } else if let Some(name) = rest.strip_prefix("filename=") {
            rest = name;
            part.file_name = word(&mut rest, &[';']);
        } else {
            let unknown = word(&mut rest, &[';']);
            let what = unknown.split('=').next().unwrap_or_default();
            notes.push(format!(
                "part \"{}\" has \"{what}\", which could not be converted",
                part.name
            ));
        }
    }
    Ok(part)
}

/// The value of `--form-string`, with no special characters.
pub(super) fn literal(text: &str) -> Result<PartDoc, Unreadable> {
    let (name, value) = named(text)?;
    Ok(PartDoc {
        name,
        value: value.to_owned(),
        ..PartDoc::default()
    })
}

fn named(text: &str) -> Result<(String, &str), Unreadable> {
    let (name, value) = text
        .split_once('=')
        .ok_or_else(|| Unreadable::new(format!("form part \"{text}\" is missing =")))?;
    Ok((name.to_owned(), value))
}

/// A word ending at one of the `ends`, or a whole double-quoted segment.
fn word(rest: &mut &str, ends: &[char]) -> String {
    let text = *rest;
    let mut chars = text.char_indices();
    if text.starts_with('"') {
        chars.next();
        let mut word = String::new();
        while let Some((at, c)) = chars.next() {
            match c {
                '\\' if text[at + 1..].starts_with(['\\', '"']) => {
                    word.extend(chars.next().map(|(_, c)| c));
                }
                '"' => {
                    let after = &text[at + 1..];
                    *rest = &after[after.find(ends).unwrap_or(after.len())..];
                    return word;
                }
                c => word.push(c),
            }
        }
    }
    let end = text.find(ends).unwrap_or(text.len());
    *rest = &text[end..];
    text[..end].to_owned()
}
