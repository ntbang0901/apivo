//! What the person moving a test suite should review: where passwords were written out, and scripts that do not run right yet.

use s1post_store::{Doc, RequestDoc, Tree};
use serde_json::Value;

use super::{check, variables::Variables};
use crate::{Bundle, Note};

/// Listing more than this only clutters the notes.
const MOST_PLACES: usize = 30;

/// Nobody reads a sentence naming more than this.
const MOST_NAMES: usize = 10;

/// Names joined with commas; a long list shows only the first ones and how many remain.
pub fn listed<S: AsRef<str>>(names: &[S]) -> String {
    let shown: Vec<&str> = names.iter().take(MOST_NAMES).map(AsRef::as_ref).collect();
    let shown = shown.join(", ");
    match names.len().saturating_sub(MOST_NAMES) {
        0 => shown,
        more => format!("{shown} and {more} more"),
    }
}

/// Scripts with a syntax error, or still holding `${=…}`, `${__…}` that only the old tool understands. The location is the name path in
/// the collection.
pub fn check_scripts(collection: &Tree) -> Vec<Note> {
    let mut found = vec![];
    each_request(collection, "", &mut |place, doc| {
        let scripts = [&doc.scripts.before_request, &doc.scripts.after_response];
        for code in scripts.into_iter().filter(|code| !code.is_empty()) {
            let problem = if ["${=", "${#", "${__"].iter().any(|one| code.contains(one)) {
                "the script still has Groovy expressions or functions of the old tool, comparisons using them will be wrong"
                    .to_owned()
            } else if let Some(reason) = check::syntax_error(code) {
                format!("the script has a syntax error: {reason}")
            } else {
                continue;
            };
            found.push(Note {
                place: place.to_owned(),
                text: problem,
            });
        }
    });
    found
}

/// Add to `bundle` what needs review in the collection just converted.
pub fn add(bundle: &mut Bundle, variables: &Variables) {
    let mut names: Vec<String> = vec![];
    for (_, name) in &variables.secrets {
        let name = format!("{{{{{name}}}}}");
        if !names.contains(&name) {
            names.push(name);
        }
    }
    let mut notes = vec![];
    for collection in &bundle.collections {
        let mut places = vec![];
        each_request(collection, "", &mut |place, doc| {
            if let Some(text) = written_in(doc, &names) {
                places.push(Note {
                    place: place.to_owned(),
                    text,
                });
            }
        });
        let more = places.len().saturating_sub(MOST_PLACES);
        places.truncate(MOST_PLACES);
        if more > 0 {
            places.push(Note {
                place: String::new(),
                text: format!("other requests that also use those secret variables: {more}"),
            });
        }
        notes.extend(places);
        notes.extend(check_scripts(collection));
    }
    if !names.is_empty() {
        bundle.note(
            "",
            format!(
                "Hardcoded values in the old file became secret variables {}; workspace files do \
                 not contain the values",
                listed(&names)
            ),
        );
    }
    bundle.notes.extend(notes);
}

/// One sentence saying which secret variables sit where in the request.
fn written_in(doc: &RequestDoc, names: &[String]) -> Option<String> {
    let mut parts: Vec<(String, String)> = vec![("URL".into(), doc.url.clone())];
    let fields = [
        ("param", &doc.params),
        ("param", &doc.path_params),
        ("header", &doc.headers),
    ];
    for (kind, list) in fields {
        for field in list {
            let value = field.value.clone().unwrap_or_default();
            parts.push((format!("{kind} {}", field.name), value));
        }
    }
    let body = &doc.body;
    let form = body.form.iter().filter_map(|field| field.value.clone());
    let multipart = body.parts.iter().map(|part| part.value.clone());
    let all: Vec<String> = std::iter::once(body.text.clone())
        .chain(form)
        .chain(multipart)
        .collect();
    parts.push(("body".into(), all.join("\n")));
    if let Some(auth) = &doc.auth {
        let values = auth.params.values().filter_map(Value::as_str);
        parts.push(("auth".into(), values.collect::<Vec<_>>().join("\n")));
    }
    parts.push(("script".into(), doc.scripts.before_request.clone()));
    let mut places = vec![];
    let mut used = vec![];
    for (place, text) in parts {
        let inside = used_in(&text, names);
        if inside.is_empty() {
            continue;
        }
        places.push(place);
        used.extend(
            inside
                .into_iter()
                .filter(|name| !used.contains(name))
                .collect::<Vec<_>>(),
        );
    }
    if places.is_empty() {
        return None;
    }
    places.dedup();
    let used: Vec<&str> = used.into_iter().map(String::as_str).collect();
    Some(format!(
        "used in {}: secret variables {}, made from hardcoded values in the old file",
        places.join(", "),
        listed(&used)
    ))
}

/// The variables in `names` this text refers to. Read one `{{…}}` at a time, so the time does not grow with
/// the number of variables.
fn used_in<'n>(text: &str, names: &'n [String]) -> Vec<&'n String> {
    let mut found: Vec<&String> = vec![];
    let mut rest = text;
    while let Some(at) = rest.find("{{") {
        rest = &rest[at..];
        let Some(end) = rest.find("}}") else { break };
        let used = names.iter().find(|name| **name == rest[..end + 2]);
        found.extend(used.filter(|name| !found.contains(name)));
        rest = &rest[2..];
    }
    found
}

fn each_request(tree: &Tree, place: &str, visit: &mut dyn FnMut(&str, &RequestDoc)) {
    if let Doc::Request(doc) = tree.doc.as_ref() {
        visit(place, doc);
    }
    for child in &tree.children {
        let name = child.doc.name();
        let inside = match place {
            "" => name.to_owned(),
            place => format!("{place} / {name}"),
        };
        each_request(child, &inside, visit);
    }
}
