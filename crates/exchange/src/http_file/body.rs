//! Bodies written in `.http` files, including bodies read from other files and multipart bodies.

use s1post_store::{BodyDoc, BodyKind, Field, PartDoc, PartKind};

use crate::{Beside, foreign};

/// The body and what the user should be told. `content_type` is the value of that header.
pub(super) fn read(
    lines: &[String],
    content_type: &str,
    beside: &dyn Beside,
    lost: &mut Vec<String>,
) -> BodyDoc {
    let mime = content_type.split(';').next().unwrap_or_default().trim();
    if lines.is_empty() {
        return BodyDoc::default();
    }
    if mime.eq_ignore_ascii_case("multipart/form-data") {
        return BodyDoc {
            kind: BodyKind::Multipart,
            parts: parts(lines, content_type, lost),
            ..BodyDoc::default()
        };
    }
    if let [only] = lines
        && let Some(path) = file_reference(only)
    {
        return from_file(path, mime, beside, lost);
    }
    if mime.eq_ignore_ascii_case("application/x-www-form-urlencoded") {
        let joined: String = lines.iter().map(|line| line.trim()).collect();
        return BodyDoc {
            kind: BodyKind::Form,
            form: foreign::form_pairs(&joined),
            ..BodyDoc::default()
        };
    }
    let text = lines.join("\n");
    let kind = match mime {
        "" if text.trim_start().starts_with(['{', '[']) => BodyKind::Json,
        mime => foreign::text_kind(mime),
    };
    BodyDoc {
        kind,
        text,
        ..BodyDoc::default()
    }
}

/// GraphQL: the query, a blank line, then variables as JSON.
pub(super) fn graphql(lines: &[String]) -> BodyDoc {
    let text = lines.join("\n");
    let (query, variables) = text
        .rfind("\n\n{")
        .map_or((text.as_str(), ""), |at| (&text[..at], &text[at + 2..]));
    BodyDoc {
        kind: BodyKind::GraphQl,
        query: query.trim().to_owned(),
        variables: variables.trim().to_owned(),
        ..BodyDoc::default()
    }
}

/// `< ./x.json`, or `<@ ./x.json` to also replace variables inside the file.
fn file_reference(line: &str) -> Option<&str> {
    let rest = line.trim().strip_prefix('<')?;
    let rest = match rest.strip_prefix('@') {
        // An encoding name may follow `@`.
        Some(rest) => rest.split_once(' ').map(|(_, path)| path)?,
        None => rest.strip_prefix(' ')?,
    };
    Some(rest.trim()).filter(|path| !path.is_empty())
}

fn from_file(path: &str, mime: &str, beside: &dyn Beside, lost: &mut Vec<String>) -> BodyDoc {
    let text = beside
        .read(path.trim_start_matches("./"))
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok());
    match text {
        Some(text) => BodyDoc {
            kind: match mime {
                "" => BodyKind::Json,
                mime => foreign::text_kind(mime),
            },
            text,
            ..BodyDoc::default()
        },
        None => {
            lost.push(format!(
                "could not read the content of file {path}, check the path on the Body tab"
            ));
            BodyDoc {
                kind: BodyKind::File,
                file: path.to_owned(),
                ..BodyDoc::default()
            }
        }
    }
}

fn parts(lines: &[String], content_type: &str, lost: &mut Vec<String>) -> Vec<PartDoc> {
    let Some((_, boundary)) = content_type.split_once("boundary=") else {
        lost.push("the Content-Type header of the multipart body has no boundary".to_owned());
        return vec![];
    };
    let boundary = format!(
        "--{}",
        boundary
            .split(';')
            .next()
            .unwrap_or_default()
            .trim()
            .trim_matches('"')
    );
    let end = format!("{boundary}--");
    let mut blocks: Vec<Vec<&str>> = vec![];
    for line in lines {
        if line.trim() == end {
            break;
        }
        if line.trim() == boundary {
            blocks.push(vec![]);
        } else if let Some(block) = blocks.last_mut() {
            block.push(line);
        }
    }
    blocks.iter().filter_map(|block| part(block)).collect()
}

fn part(block: &[&str]) -> Option<PartDoc> {
    let split = block.iter().position(|line| line.trim().is_empty())?;
    let (head, value) = (&block[..split], &block[split + 1..]);
    let header = |wanted: &str| {
        head.iter().find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.trim()
                .eq_ignore_ascii_case(wanted)
                .then(|| value.trim().to_owned())
        })
    };
    let disposition = header("content-disposition")?;
    let quoted = |key: &str| {
        let (_, rest) = disposition.split_once(&format!(" {key}=\""))?;
        Some(rest.split('"').next().unwrap_or_default().to_owned())
    };
    let file = value.first().and_then(|line| file_reference(line));
    let file_name = quoted("filename").unwrap_or_default();
    let is_file = file.is_some();
    Some(PartDoc {
        name: quoted("name")?,
        kind: match is_file {
            true => PartKind::File,
            false => PartKind::Text,
        },
        value: match is_file {
            true => String::new(),
            false => value.join("\n"),
        },
        files: file.map(str::to_owned).into_iter().collect(),
        file_name,
        content_type: header("content-type").unwrap_or_default(),
        ..PartDoc::default()
    })
}

/// Headers that collide with what the body type sets itself.
pub(super) fn drop_boundary_header(body: &BodyDoc, headers: &mut Vec<Field>) {
    if body.kind == BodyKind::Multipart {
        headers.retain(|header| !header.name.eq_ignore_ascii_case("content-type"));
    }
}
