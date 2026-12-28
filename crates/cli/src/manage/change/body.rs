//! A request body: type, content, form fields and the GraphQL parts.

use anyhow::Result;
use s1post_store::{BodyDoc, BodyKind, PartDoc, PartKind};

use super::{pair, set_fields};
use crate::{
    args::{BodyType, RequestChange},
    fail::Fail,
    manage::{input::Input, safe},
};

fn kind_of(typed: BodyType) -> BodyKind {
    match typed {
        BodyType::None => BodyKind::None,
        BodyType::Json => BodyKind::Json,
        BodyType::Xml => BodyKind::Xml,
        BodyType::Html => BodyKind::Html,
        BodyType::Javascript => BodyKind::JavaScript,
        BodyType::Text => BodyKind::Text,
        BodyType::Form => BodyKind::Form,
        BodyType::Multipart => BodyKind::Multipart,
        BodyType::File => BodyKind::File,
        BodyType::Graphql => BodyKind::GraphQl,
    }
}

/// The type guessed from the text when the request has no text body yet.
fn guess(text: &str) -> BodyKind {
    let text = text.trim_start();
    if text.starts_with(['{', '[']) && !text.starts_with("{{") {
        BodyKind::Json
    } else if text.starts_with('<') {
        BodyKind::Xml
    } else {
        BodyKind::Text
    }
}

pub fn set(body: &mut BodyDoc, change: &RequestChange, input: &mut Input) -> Result<()> {
    if let Some(typed) = change.body_type {
        body.kind = kind_of(typed);
    }
    if !change.form.is_empty() {
        return form(body, &change.form, input);
    }
    let Some(typed) = &change.body else {
        return Ok(());
    };
    if body.kind == BodyKind::File {
        body.file = input.attachment(typed.strip_prefix('@').unwrap_or(typed))?;
        return Ok(());
    }
    let text = input.read(typed)?;
    match body.kind {
        BodyKind::GraphQl => body.query = text,
        BodyKind::Json | BodyKind::Xml | BodyKind::Html | BodyKind::JavaScript | BodyKind::Text => {
            body.text = text
        }
        BodyKind::None | BodyKind::Form | BodyKind::Multipart | BodyKind::File => {
            if matches!(change.body_type, Some(BodyType::Form | BodyType::Multipart)) {
                return Err(Fail::usage("set a form body with --form name=value").into());
            }
            body.kind = guess(&text);
            body.text = text;
        }
    }
    Ok(())
}

pub fn graphql(body: &mut BodyDoc, change: &RequestChange, input: &mut Input) -> Result<()> {
    if change.variables.is_none() && change.operation_name.is_none() {
        return Ok(());
    }
    if body.kind == BodyKind::None {
        body.kind = BodyKind::GraphQl;
    }
    if body.kind != BodyKind::GraphQl {
        return Err(Fail::usage(
            "--variables and --operation-name only work with a GraphQL body; add --body-type \
             graphql",
        )
        .into());
    }
    if let Some(typed) = &change.variables {
        body.variables = input.read(typed)?;
    }
    if let Some(name) = &change.operation_name {
        body.operation_name = name.trim().to_owned();
    }
    Ok(())
}

fn form(body: &mut BodyDoc, cells: &[String], input: &Input) -> Result<()> {
    let cells = cells
        .iter()
        .map(|cell| pair(cell, "--form"))
        .collect::<Result<Vec<_>>>()?;
    let has_file = cells.iter().any(|(_, value)| value.starts_with('@'));
    if body.kind != BodyKind::Multipart {
        if has_file && body.kind == BodyKind::Form && !body.form.is_empty() {
            return Err(
                Fail::usage("this form cannot send files; add --body-type multipart").into(),
            );
        }
        body.kind = if has_file {
            BodyKind::Multipart
        } else {
            BodyKind::Form
        };
    }
    if body.kind == BodyKind::Form {
        for (name, value) in &cells {
            safe::field(name, value)?;
        }
        set_fields(&mut body.form, &cells, false);
        return Ok(());
    }
    for (nth, (name, value)) in cells.iter().enumerate() {
        let mut part = PartDoc {
            name: name.clone(),
            ..PartDoc::default()
        };
        match value.strip_prefix('@') {
            Some(path) if !path.starts_with('@') => {
                part.kind = PartKind::File;
                part.files = vec![input.attachment(path)?];
            }
            other => {
                part.value = other.unwrap_or(value).to_owned();
                safe::field(name, &part.value)?;
            }
        }
        // As with query params: replace existing fields, while repeats in one command make several fields.
        let again = cells[..nth].iter().any(|(before, _)| before == name);
        let same = |one: &PartDoc| one.name == *name;
        let at = match again {
            true => body.parts.iter().rposition(same).map(|at| at + 1),
            false => {
                let first = body.parts.iter().position(same);
                body.parts.retain(|one| !same(one));
                first
            }
        };
        body.parts.insert(at.unwrap_or(body.parts.len()), part);
    }
    Ok(())
}
