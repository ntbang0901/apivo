//! Collection v2.1, environments and globals exactly in the shape Postman exports.

mod adapt;
mod dump;
mod omissions;

pub use dump::DataDump;

use std::time::SystemTime;

use s1post_model::{ScopeFile, scope_to_value};
use s1post_store::{BodyKind, Doc, EnvironmentDoc, scope_from_environment};
use serde::Serialize;
use serde_json::{Value, ser::PrettyFormatter};

use super::{Export, Omission, OutFile, Output, Writer, environments::flattened, names::Names};
use crate::Chosen;

pub struct Collections;

impl Writer for Collections {
    fn id(&self) -> &'static str {
        "postman"
    }

    fn holds(&self, doc: &Doc, pointer: &str) -> bool {
        holds(doc, pointer)
    }

    fn write(&self, export: &Export, _: &Chosen) -> Result<Output, String> {
        let converted = Converted::of(export);
        let mut names = Names::default();
        let mut files = vec![];
        let mut add = |name: &str, ending: &str, value: &Value| {
            files.push(OutFile {
                path: names.free("", name, ending),
                bytes: pretty(value)?,
            });
            Ok::<_, String>(())
        };
        for part in &converted.collections {
            add(&part.name, ".postman_collection.json", &part.value)?;
        }
        for part in &converted.environments {
            add(&part.name, ".postman_environment.json", &part.value)?;
        }
        if let Some(globals) = &converted.globals {
            add(&export.workspace, ".postman_globals.json", globals)?;
        }
        Ok(Output {
            files,
            omissions: converted.omissions,
        })
    }
}

/// Postman keeps the text of unselected body types too, except GraphQL.
fn holds(doc: &Doc, pointer: &str) -> bool {
    // Own proxies are not written.
    if pointer.starts_with("/settings/proxy/") {
        return false;
    }
    let doc = match doc {
        Doc::Request(doc) => doc,
        Doc::Dataset(_) | Doc::WebSocket(_) | Doc::Grpc(_) | Doc::Mock(_) => return false,
        Doc::Collection(_) | Doc::Folder(_) | Doc::Environment(_) => return true,
    };
    let is_graphql = matches!(pointer, "/body/query" | "/body/variables");
    !pointer.starts_with("/savedBodies/") && (!is_graphql || doc.body.kind == BodyKind::GraphQl)
}

struct Part {
    id: String,
    name: String,
    value: Value,
}

/// Everything converted to Postman's shape, not yet split into files.
struct Converted {
    collections: Vec<Part>,
    environments: Vec<Part>,
    globals: Option<Value>,
    omissions: Vec<Omission>,
}

impl Converted {
    fn of(export: &Export) -> Self {
        let mut omissions = vec![];
        let collections = export
            .collections
            .iter()
            .map(|tree| {
                omissions::of_tree(tree, &mut omissions);
                Part {
                    id: tree.id.clone(),
                    name: tree.doc.name().to_owned(),
                    value: adapt::collection(tree),
                }
            })
            .collect();
        let environments = flattened(export)
            .into_iter()
            .map(|(environment, doc, base)| {
                omissions::of_environment(environment, base, &mut omissions);
                Part {
                    id: environment.id.clone(),
                    name: doc.name.clone(),
                    value: scope(Some(&environment.id), &doc, ScopeFile::Environment),
                }
            })
            .collect();
        let globals = export.globals.as_ref().map(|doc| {
            omissions::of_globals(doc, &mut omissions);
            scope(None, doc, ScopeFile::Globals)
        });
        Self {
            collections,
            environments,
            globals,
            omissions,
        }
    }
}

fn scope(id: Option<&str>, doc: &EnvironmentDoc, kind: ScopeFile) -> Value {
    let doc = adapt::environment(doc);
    let mut scope = scope_from_environment(id, &doc);
    if kind == ScopeFile::Globals {
        scope.name = Some("Globals".into());
    }
    let mut value = scope_to_value(&scope, kind, SystemTime::UNIX_EPOCH);
    // The export time would make two exports of the same data differ.
    if let Some(map) = value.as_object_mut() {
        map.shift_remove("_postman_exported_at");
    }
    value
}

/// Indented with tabs like Postman, so a file already in Git only differs where something really changed.
fn pretty(value: &Value) -> Result<Vec<u8>, String> {
    let mut bytes = vec![];
    let tab = PrettyFormatter::with_indent(b"\t");
    let mut writer = serde_json::Serializer::with_formatter(&mut bytes, tab);
    value
        .serialize(&mut writer)
        .map_err(|error| error.to_string())?;
    bytes.push(b'\n');
    Ok(bytes)
}

#[cfg(test)]
mod real;
#[cfg(test)]
mod tests;
