//! Mentions of items, files or vault items that may no longer exist.

use std::{collections::HashMap, path::Path};

use super::{Finding, FindingCode, Item, finding, line_of};
use crate::{BodyDoc, BodyKind, Doc, Kind, PartKind};

struct Known<'a> {
    ids: &'a HashMap<String, Kind>,
    /// Names of all requests, for `$response('Name')`.
    requests: Vec<&'a str>,
    /// Example IDs of each request. Requests that follow an original are not here, because the
    /// examples may be on the original.
    examples: HashMap<&'a str, Vec<&'a str>>,
}

impl Known<'_> {
    fn is(&self, id: &str, kind: Kind) -> bool {
        self.ids.get(id) == Some(&kind)
    }

    fn exists(&self, id: &str) -> bool {
        self.ids.contains_key(id)
    }
}

pub(super) fn check(
    root: &Path,
    items: &[Item],
    ids: &HashMap<String, Kind>,
    vault: Option<&[String]>,
    findings: &mut Vec<Finding>,
) {
    let known = Known {
        ids,
        requests: items
            .iter()
            .filter(|item| item.kind == Kind::Request)
            .map(|item| item.parsed.doc.name())
            .collect(),
        examples: items.iter().filter_map(own_examples).collect(),
    };
    for item in items {
        let mut lost = vec![];
        pointers(&item.parsed.doc, &known, &mut lost);
        files(root, &item.parsed.doc, &mut lost);
        definition(root, &item.parsed.doc, &mut lost);
        examples(&item.parsed.doc, &mut lost);
        let text = &item.text;
        for wanted in calls(text, "$response(") {
            let found = match wanted.rsplit_once(" #") {
                Some((_, id)) => known.ids.keys().any(|known| known.starts_with(id)),
                None => known.requests.contains(&wanted.as_str()),
            };
            if !found && !wanted.contains("{{") {
                lost.push(Lost {
                    message: format!(
                        "reads the response of request \"{wanted}\", which is no longer in the \
                            workspace"
                    ),
                    before: "$response(",
                    name: wanted,
                });
            }
        }
        if let Some(vault) = vault {
            for name in vault_names(text) {
                if !vault.contains(&name) {
                    lost.push(Lost {
                        message: format!(
                            "points to \"{name}\", which is not in this machine's \
                            vault"
                        ),
                        before: "{{vault:",
                        name,
                    });
                }
            }
        }
        lost.sort();
        lost.dedup();
        for one in lost {
            findings.push(Finding {
                line: line_of(text, |line| {
                    line.contains(one.before) && line.contains(&one.name)
                }),
                ..finding(&item.path, FindingCode::MissingReference, one.message)
            });
        }
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Lost {
    message: String,
    /// The text before the mention, because the name alone may be on another line, such as this
    /// file's own name.
    before: &'static str,
    name: String,
}

fn pointers(doc: &Doc, known: &Known, lost: &mut Vec<Lost>) {
    let mut gone = |message: &str, id: &str| {
        lost.push(Lost {
            message: message.to_owned(),
            before: "",
            name: id.to_owned(),
        });
    };
    let auth = match doc {
        Doc::Request(doc) => {
            if let Some(link) = &doc.link
                && !known.is(&link.to, Kind::Request)
            {
                gone("the original this request follows is gone", &link.to);
            }
            &doc.auth
        }
        Doc::Environment(doc) => {
            if let Some(from) = &doc.extends
                && !known.is(from, Kind::Environment)
            {
                gone("the inherited environment is gone", from);
            }
            return;
        }
        Doc::Collection(doc) => {
            for id in &doc.environments {
                if !known.is(id, Kind::Environment) {
                    gone("an environment attached to the collection is gone", id);
                }
            }
            for run in &doc.runs {
                for id in run.clone().targets() {
                    if !known.exists(id) {
                        gone("a run configuration points to an item that is gone", id);
                    }
                }
            }
            &doc.auth
        }
        Doc::Folder(doc) => &doc.auth,
        Doc::Dataset(doc) => {
            for view in &doc.views {
                if let Some(id) = &view.source
                    && !doc.sources.iter().any(|source| source.id == *id)
                {
                    gone("the source a view queries directly is gone", id);
                }
            }
            return;
        }
        Doc::WebSocket(doc) => &doc.auth,
        Doc::Grpc(doc) => &doc.auth,
        Doc::Mock(doc) => {
            if let Some(id) = &doc.collection
                && !known.is(id, Kind::Collection)
            {
                gone("the mock's collection is gone", id);
            }
            if let Some(id) = &doc.environment
                && !known.is(id, Kind::Environment)
            {
                gone("the mock's environment is gone", id);
            }
            if let Some(at) = &doc.address
                && !known.is(&at.environment, Kind::Environment)
            {
                gone(
                    "an environment redirected to the mock is gone",
                    &at.environment,
                );
            }
            for (request, example) in doc.scenarios.iter().flat_map(|one| &one.pins) {
                if !known.is(request, Kind::Request) {
                    gone(
                        "the request a scenario pins an example for is gone",
                        request,
                    );
                } else if let Some(examples) = known.examples.get(request.as_str())
                    && !examples.contains(&example.as_str())
                {
                    gone("an example pinned in a scenario is gone", example);
                }
            }
            return;
        }
    };
    if let Some(auth) = auth.as_ref().filter(|auth| auth.kind == "loginRequest")
        && let Some(id) = auth.params.get("request").and_then(|id| id.as_str())
        && !id.is_empty()
        && !known.is(id, Kind::Request)
    {
        gone("the sign-in request used to get the token is gone", id);
    }
}

fn own_examples(item: &Item) -> Option<(&str, Vec<&str>)> {
    let Doc::Request(doc) = &item.parsed.doc else {
        return None;
    };
    let ids = doc.examples.iter().map(|one| one.id.as_str()).collect();
    let id = item.parsed.id.as_deref()?;
    doc.link.is_none().then_some((id, ids))
}

fn body_files(body: &BodyDoc) -> Vec<&str> {
    match body.kind {
        BodyKind::File => vec![&body.file],
        BodyKind::Multipart => body
            .parts
            .iter()
            .filter(|part| part.kind == PartKind::File && part.enabled && part.content.is_empty())
            .flat_map(|part| part.files.iter().map(String::as_str))
            .collect(),
        _ => vec![],
    }
}

fn definition(root: &Path, doc: &Doc, lost: &mut Vec<Lost>) {
    let found = match doc {
        Doc::Grpc(doc) => &doc.definition,
        Doc::Collection(doc) => &doc.grpc.definition,
        Doc::Folder(doc) => &doc.grpc.definition,
        _ => return,
    };
    // While asking the server directly, the file list is not used.
    let Some(used) = found.as_ref().filter(|found| !found.reflection) else {
        return;
    };
    let files = used.files.iter().map(|path| ("gRPC definition file", path));
    let folders = used.import_paths.iter();
    let folders = folders.map(|path| ("gRPC import folder", path));
    for (what, path) in files.chain(folders) {
        let is_elsewhere = path.contains("://") || path.contains("{{");
        // `files` accepts folders too, so only ask whether it exists.
        if !path.is_empty() && !is_elsewhere && !root.join(path).exists() {
            lost.push(Lost {
                message: format!("{what} \"{path}\" is gone"),
                before: "",
                name: path.clone(),
            });
        }
    }
}

fn files(root: &Path, doc: &Doc, lost: &mut Vec<Lost>) {
    let (what, files) = match doc {
        Doc::Request(doc) => ("attached file", body_files(&doc.body)),
        Doc::Dataset(doc) => (
            "data file",
            doc.sources.iter().map(|one| one.path.as_str()).collect(),
        ),
        _ => return,
    };
    for file in files {
        // A path with variables is only known when sending.
        if !file.is_empty() && !file.contains("{{") && !root.join(file).is_file() {
            lost.push(Lost {
                message: format!("{what} \"{file}\" is gone"),
                before: "",
                name: file.to_owned(),
            });
        }
    }
}

/// A check row comparing with a renamed or deleted example fails on every run.
fn examples(doc: &Doc, lost: &mut Vec<Lost>) {
    let Doc::Request(doc) = doc else { return };
    // The example may be on the original request.
    if doc.link.is_some() {
        return;
    }
    let wanted = doc.checks.iter().filter(|row| row.check == "example");
    for name in wanted.map(|row| &row.path).filter(|name| !name.is_empty()) {
        if !doc.examples.iter().any(|example| example.name == *name) {
            lost.push(Lost {
                message: format!(
                    "a check row compares with example \"{name}\", which this request no longer \
                        has"
                ),
                before: "path:",
                name: name.clone(),
            });
        }
    }
}

/// The first string passed to each `name(` call, for example the request name in `$response('Name',
/// …)`.
fn calls(text: &str, name: &str) -> Vec<String> {
    text.split(name)
        .skip(1)
        .filter_map(|rest| {
            let rest = rest.trim_start();
            // In YAML, a single quote between single quotes is written twice.
            let (quote, rest) = ["''", "'", "\\\"", "\""]
                .iter()
                .find_map(|quote| Some((*quote, rest.strip_prefix(quote)?)))?;
            Some(rest.split_once(quote)?.0.to_owned())
        })
        .collect()
}

fn vault_names(text: &str) -> Vec<String> {
    text.split("{{vault:")
        .skip(1)
        .filter_map(|rest| Some(rest.split_once("}}")?.0.trim().to_owned()))
        .filter(|name| !name.is_empty() && !name.contains('{'))
        .collect()
}
