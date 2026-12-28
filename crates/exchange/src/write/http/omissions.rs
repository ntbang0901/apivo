//! What a `.http` file cannot do.

use s1post_store::{BodyKind, Doc, EnvironmentDoc, PartKind, RequestDoc, Scripts, Tree};
use serde_json::Value;

use super::body::{UNNAMED, readable};
use crate::{
    own_syntax,
    write::{Omission, OmissionNote, attached},
};

/// Auth types that can be written as a header at least one reader understands.
const WRITTEN: [&str; 7] = [
    "none", "bearer", "basic", "digest", "apikey", "awsv4", "oauth2",
];
/// Built-in variables that `.http` readers also have.
const SHARED: [&str; 3] = ["$timestamp", "$randomInt", "$uuid"];

pub(super) fn of_tree(tree: &Tree, found: &mut Vec<Omission>) {
    tree.visit(&mut |one| {
        for note in of_doc(&one.doc) {
            found.push(Omission {
                item: one.id.clone(),
                note,
            });
        }
    });
}

fn of_doc(doc: &Doc) -> Vec<OmissionNote> {
    let mut notes = vec![];
    let (auth, scripts, checks) = match doc {
        Doc::Collection(doc) => (&doc.auth, &doc.scripts, &doc.checks),
        Doc::Folder(doc) => (&doc.auth, &doc.scripts, &doc.checks),
        Doc::Request(doc) => {
            of_request(doc, &mut notes);
            (&doc.auth, &doc.scripts, &doc.checks)
        }
        Doc::WebSocket(_) | Doc::Grpc(_) => {
            return vec![OmissionNote::ItemNotWritten {
                kind: doc.kind().title().into(),
            }];
        }
        Doc::Environment(_) | Doc::Dataset(_) | Doc::Mock(_) => return notes,
    };
    if let Some(auth) = auth {
        let kind = auth.kind.as_str();
        let token = auth.params.get("accessToken").and_then(Value::as_str);
        if !WRITTEN.contains(&kind) || kind == "oauth2" && token.is_none_or(str::is_empty) {
            notes.push(OmissionNote::AuthNotWritten { kind: kind.into() });
        } else if kind == "awsv4" {
            notes.push(OmissionNote::AwsNeedsVsCode);
        }
    }
    if *scripts != Scripts::default() {
        notes.push(match doc {
            Doc::Request(_) => OmissionNote::RequestScripts,
            _ => OmissionNote::SharedScripts,
        });
    }
    if !checks.is_empty() {
        notes.push(match doc {
            Doc::Request(_) => OmissionNote::RequestChecks,
            _ => OmissionNote::SharedChecks,
        });
    }
    notes.extend(strange_note(&serde_json::to_value(doc).unwrap_or_default()));
    notes
}

/// Environments and globals go into the env file, so they may also hold things the reader does not understand.
pub(super) fn of_scope(item: &str, doc: &EnvironmentDoc, found: &mut Vec<Omission>) {
    let value = serde_json::to_value(doc).unwrap_or_default();
    found.extend(strange_note(&value).map(|note| Omission {
        item: item.to_owned(),
        note,
    }));
}

fn strange_note(value: &Value) -> Option<OmissionNote> {
    let mut strange: Vec<String> = own_syntax(value)
        .iter()
        .map(|name| format!("{{{{{name}}}}}"))
        .collect();
    let text = value.to_string();
    // Vault entries and built-in variables are not expressions, so `own_syntax` does not list them.
    let ours = s1post_model::variable_names(&text)
        .filter(|name| {
            name.starts_with("vault:") || name.starts_with('$') && !SHARED.contains(name)
        })
        .map(|name| format!("{{{{{name}}}}}"));
    strange.extend(ours);
    strange.sort_unstable();
    strange.dedup();
    (!strange.is_empty()).then(|| OmissionNote::ReaderMayNotKnow {
        names: strange.join(", "),
    })
}

fn of_request(doc: &RequestDoc, notes: &mut Vec<OmissionNote>) {
    if doc.link.is_some() {
        notes.push(OmissionNote::Link);
    }
    if !doc.examples.is_empty() {
        notes.push(OmissionNote::ExamplesNotWritten);
    }
    if !doc.saved_bodies.is_empty() {
        let count = doc.saved_bodies.len().try_into().unwrap_or(u32::MAX);
        notes.push(OmissionNote::SavedBodies { count });
    }
    for path in attached(&doc.body) {
        notes.push(OmissionNote::Attachment { path: path.into() });
    }
    if doc.body.kind == BodyKind::Multipart {
        for part in &doc.body.parts {
            let is_inline = part.files.is_empty() && !part.content.is_empty();
            if part.kind == PartKind::File && is_inline && readable(&part.content).is_none() {
                let name = Some(&part.file_name).filter(|name| !name.is_empty());
                notes.push(OmissionNote::BinaryPart {
                    name: name.map_or(UNNAMED, String::as_str).into(),
                });
            }
        }
    }
    let is_mark = |line: &str| {
        ["###", "< ", "> "]
            .iter()
            .any(|mark| line.starts_with(mark))
    };
    if doc.body.text.lines().any(is_mark) {
        notes.push(OmissionNote::BodyMarks);
    }
}
