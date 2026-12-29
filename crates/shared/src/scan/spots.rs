//! Suspected secrets in one document.

use apivo_scan::{Context, Finding, NamedField, SHORT, Scanner, comments, hash, walk};
use apivo_store::{Doc, EARLIER_MANIFEST, Field, Manifest, is_manifest_path};

use crate::Error;

pub struct Spot {
    /// JSON pointer to the field, empty when the whole file is checked as raw text.
    pub pointer: String,
    /// Name of the field's header, parameter or variable, empty when the field has none.
    pub field: String,
    /// Name of the header preset holding the field, empty everywhere else.
    pub preset: String,
    pub finding: Finding,
    /// Never leaves the Rust side.
    value: String,
    /// Position in the field, in UTF-16 units.
    pub from: u32,
    pub to: u32,
}

impl Spot {
    pub fn value(&self) -> &str {
        &self.value
    }

    /// The place used to remember values too short to remember by hash. `item` is the item ID, or
    /// the path when the whole file is checked as raw text.
    pub fn place(&self, item: &str) -> String {
        // The place is hashed into this machine's results and written into the team's list, so the
        // manifest keeps the ID it was first recorded under, whatever its file is called.
        let item = if is_manifest_path(item) {
            EARLIER_MANIFEST
        } else {
            item
        };
        format!("{item}{}", self.pointer)
    }

    /// How this value is referred to in this machine's scan results. For short values, each place
    /// is its own value.
    pub fn key(&self, salt: &str, workspace: &str, item: &str) -> String {
        if self.value.chars().count() >= SHORT {
            hash(salt, &self.value)
        } else {
            format!("{workspace}/{}:{}", self.place(item), self.from)
        }
    }
}

/// Length in UTF-16 units, like a JavaScript string.
pub fn units(text: &str) -> u32 {
    u32::try_from(text.encode_utf16().count()).unwrap_or(u32::MAX)
}

/// Suspect places in what this document would write to file.
pub fn spots(scanner: &Scanner, doc: &Doc) -> Result<Vec<Spot>, Error> {
    let value = serde_json::to_value(doc)
        .map_err(|error| Error::internal(format!("could not read the item: {error}")))?;
    let unwritten = unwritten(doc);
    let mut found = vec![];
    walk(&value, &mut |piece| {
        if unwritten.iter().any(|pointer| pointer == piece.pointer) {
            return;
        }
        found.extend(read(scanner, piece.text, piece.context, piece.pointer));
    });
    Ok(found)
}

/// Suspect places when the file at `path` is read as raw text, because it is not an item or is
/// broken. For header presets in the manifest, the header name says which field holds a secret.
pub fn spots_in_text(scanner: &Scanner, path: &str, text: &str) -> Vec<Spot> {
    let manifest = is_manifest_path(path)
        .then(|| Manifest::parse(text))
        .flatten();
    let Some(manifest) = manifest else {
        let is_code = path.ends_with(".js");
        let context = if is_code {
            Context::Code
        } else {
            Context::Text
        };
        return read(scanner, text, context, "");
    };
    let presets = manifest.header_presets.iter();
    let fields = presets.flat_map(|preset| {
        preset.headers.iter().map(|header| NamedField {
            owner: &preset.name,
            name: &header.name,
            value: header.value.as_deref().unwrap_or_default(),
        })
    });
    let found = scanner.scan_with_fields(text, fields).into_iter();
    found
        .map(|one| Spot {
            pointer: String::new(),
            field: one.field.map_or("", |field| field.name).to_owned(),
            preset: one.field.map_or("", |field| field.owner).to_owned(),
            value: one.value,
            from: units(&text[..one.finding.range.start]),
            to: units(&text[..one.finding.range.end]),
            finding: one.finding,
        })
        .collect()
}

/// Suspect places in the headers of one preset.
pub fn spots_in_headers(scanner: &Scanner, headers: &[Field]) -> Vec<Spot> {
    let written = headers.iter().flat_map(|header| {
        let value = header.value.as_deref().unwrap_or_default();
        read(scanner, value, Context::Field(&header.name), "")
    });
    written.collect()
}

/// Suspect places in the hand-written comments of the file holding `doc`. As with raw text, the app
/// cannot fix these for the user.
pub fn spots_in_comments(scanner: &Scanner, text: &str, doc: &Doc) -> Result<Vec<Spot>, Error> {
    let mut found = vec![];
    for (at, said) in comments(text) {
        let inside = read(scanner, said, Context::Text, "");
        if inside.is_empty() {
            continue;
        }
        let before = units(&text[..at]);
        found.extend(inside.into_iter().map(|spot| Spot {
            from: before + spot.from,
            to: before + spot.to,
            ..spot
        }));
    }
    if !found.is_empty() {
        let value = serde_json::to_value(doc)
            .map_err(|error| Error::internal(format!("could not read the item: {error}")))?;
        // A `#` in a description or in code does not start a comment, and those fields were already
        // checked.
        walk(&value, &mut |piece| {
            found.retain(|spot| !piece.text.contains(&spot.value))
        });
    }
    Ok(found)
}

fn read(scanner: &Scanner, text: &str, context: Context<'_>, pointer: &str) -> Vec<Spot> {
    // A long body can have thousands of places, so the position is accumulated instead of counted
    // from the start each time.
    let (mut at, mut passed) = (0, 0);
    let mut until = |end: usize| {
        passed += units(&text[at..end]);
        at = end;
        passed
    };
    let findings = scanner.scan(text, context).into_iter();
    findings
        .map(|finding| Spot {
            pointer: pointer.to_owned(),
            field: context.name().to_owned(),
            preset: String::new(),
            value: text[finding.range.clone()].to_owned(),
            from: until(finding.range.start),
            to: until(finding.range.end),
            finding,
        })
        .collect()
}

/// The copy being edited may still hold the value of a secret variable, but that value must not be
/// written to file.
fn unwritten(doc: &Doc) -> Vec<String> {
    let variables = match doc {
        Doc::Collection(doc) => &doc.variables,
        Doc::Environment(doc) => &doc.variables,
        Doc::Folder(_)
        | Doc::Request(_)
        | Doc::WebSocket(_)
        | Doc::Grpc(_)
        | Doc::Dataset(_)
        | Doc::Mock(_) => {
            return vec![];
        }
    };
    let secret = variables.iter().enumerate();
    secret
        .filter(|(_, variable)| variable.secret && variable.vault_item().is_none())
        .map(|(index, _)| format!("/variables/{index}/value"))
        .collect()
}
