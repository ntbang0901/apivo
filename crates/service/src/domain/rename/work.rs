//! Places that will change in one item, and its content afterwards.

use s1post_exchange::uses::{self, Scopes, Use};
use s1post_store::Doc;
use serde::Serialize;
use ts_rs::TS;

use super::reach::Spot;
use crate::{
    ApiError,
    domain::search::{
        change::rewrite,
        places::{Place, parts_of},
    },
};

/// Text around a use, in characters.
const AROUND: usize = 60;

/// One use of a variable, enough for the user to recognise it.
#[derive(Clone, Debug, Serialize, TS)]
pub(super) struct VariableUse {
    pub place: Place,
    /// JSON pointer of the field in the document, such as `/headers/0/value`.
    pub pointer: String,
    /// Position of the name in the field, in UTF-16 units. Empty when the field is secret.
    pub from: u32,
    pub to: u32,
    /// Name of the row holding it, such as a header or example name.
    pub names: Vec<String>,
    /// Line in the field, from 1. `null` when the field has one line.
    pub line: Option<u32>,
    pub before: String,
    pub after: String,
}

/// The result for one item.
pub(super) struct Found {
    pub uses: Vec<VariableUse>,
    /// A script names variables only at run time.
    pub unsure: bool,
    texts: Vec<(String, String)>,
}

impl Found {
    pub fn apply(self, doc: &Doc) -> Result<Doc, ApiError> {
        rewrite(doc, self.texts)
    }
}

/// `to` is the new name; without it only finds.
pub(super) fn look(doc: &Doc, spot: &Spot, name: &str, to: Option<&str>, scopes: Scopes) -> Found {
    let mut found = Found {
        uses: vec![],
        unsure: false,
        texts: vec![],
    };
    parts_of(doc).visit(&mut |piece| {
        if let Doc::Request(doc) = doc
            && !doc.owns(piece.at.field())
        {
            return;
        }
        let pointer = piece.at.pointer();
        let text: &str = &piece.text;
        let is_declared = piece.place == Place::Variables && pointer.ends_with("/name");
        let uses: Vec<Use> = match piece.place {
            Place::Name | Place::Docs | Place::Tags => return,
            _ if pointer.ends_with("/description") || pointer.contains("/response/") => return,
            _ if is_title(&pointer) => return,
            Place::Variables if is_declared => {
                if spot.declares && text == name {
                    let written = to.unwrap_or(name).to_owned();
                    found.texts.push((pointer, written));
                }
                return;
            }
            _ if !spot.sees => return,
            Place::Scripts => {
                let inside = uses::in_script(text, name, scopes);
                found.unsure |= inside.unsure;
                inside.uses
            }
            _ => uses::in_template(text, name),
        };
        if uses.is_empty() {
            return;
        }
        let names: Vec<String> = piece
            .names
            .iter()
            .filter(|name| !name.is_empty())
            .map(|name| (*name).to_owned())
            .collect();
        // A login field may have a password typed next to a variable.
        let is_hidden = piece.secret || piece.place == Place::Auth;
        let units = |end: usize| {
            let count = text[..end].chars().map(char::len_utf16).sum::<usize>();
            u32::try_from(count).unwrap_or(u32::MAX)
        };
        found.uses.extend(uses.iter().map(|one| VariableUse {
            place: piece.place,
            pointer: pointer.clone(),
            from: if is_hidden { 0 } else { units(one.range.start) },
            to: if is_hidden { 0 } else { units(one.range.end) },
            names: names.clone(),
            line: text.contains('\n').then(|| {
                let lines = text[..one.range.start].matches('\n').count() + 1;
                u32::try_from(lines).unwrap_or(u32::MAX)
            }),
            before: if is_hidden {
                String::new()
            } else {
                before(&text[..one.range.start])
            },
            after: if is_hidden {
                String::new()
            } else {
                after(&text[one.range.end..])
            },
        }));
        if let Some(to) = to {
            found.texts.push((pointer, uses::renamed(text, &uses, to)));
        }
    });
    found
}

/// Names of examples, saved bodies or check rows are only for reading and never substituted.
fn is_title(pointer: &str) -> bool {
    let parts: Vec<&str> = pointer.split('/').collect();
    matches!(
        parts[..],
        [
            "",
            "examples" | "savedBodies" | "messages" | "checks",
            _,
            "name"
        ]
    )
}

fn before(text: &str) -> String {
    let line = text.rsplit('\n').next().unwrap_or(text).trim_start();
    match line.char_indices().rev().nth(AROUND) {
        Some((at, _)) => format!("…{}", &line[at..]),
        None => line.to_owned(),
    }
}

fn after(text: &str) -> String {
    let line = text.split('\n').next().unwrap_or(text).trim_end();
    match line.char_indices().nth(AROUND) {
        Some((at, _)) => format!("{}…", &line[..at]),
        None => line.to_owned(),
    }
}
