//! `.http` files for JetBrains HTTP Client and the VS Code REST Client.

mod body;
mod omissions;
mod request;
mod variables;

use s1post_model::{Collection, Folder, Node};
use s1post_store::{Doc, GLOBALS, collection_to_model};

use super::{
    Export, Omission, OmissionNote, OutFile, Output, Writer, environments::flattened, names::Names,
};
use crate::{Chosen, OptionKind, OptionSpec};
use request::Inherited;
use variables::Variables;

const PUBLIC: &str = "http-client.env.json";
const PRIVATE: &str = "http-client.private.env.json";

const OPTIONS: &[OptionSpec] = &[
    OptionSpec {
        id: "split",
        kind: OptionKind::Choice {
            default: "collection",
            values: &["collection", "folder"],
        },
    },
    OptionSpec {
        id: "variables",
        kind: OptionKind::Choice {
            default: "inline",
            values: &["inline", "envFile"],
        },
    },
];

pub struct Http;

impl Writer for Http {
    fn id(&self) -> &'static str {
        "http"
    }

    fn options(&self) -> &'static [OptionSpec] {
        OPTIONS
    }

    fn holds(&self, doc: &Doc, pointer: &str) -> bool {
        // Examples and own proxies are not written, nor are the shared scripts and checks of collections and
        // folders.
        if pointer.starts_with("/examples/") || pointer.starts_with("/settings/proxy/") {
            return false;
        }
        if pointer.starts_with("/scripts/") || pointer.starts_with("/checks/") {
            return matches!(doc, Doc::Request(_));
        }
        let auth = match doc {
            Doc::Collection(doc) => &doc.auth,
            Doc::Folder(doc) => &doc.auth,
            Doc::Request(doc) => {
                if let Some(place) = pointer.strip_prefix("/body/") {
                    return body::writes(&doc.body, place);
                }
                if pointer.starts_with("/savedBodies/") {
                    return false;
                }
                &doc.auth
            }
            Doc::Dataset(_) | Doc::WebSocket(_) | Doc::Grpc(_) | Doc::Mock(_) => return false,
            Doc::Environment(_) => return true,
        };
        match (pointer.strip_prefix("/auth/"), auth) {
            (Some(name), Some(auth)) => request::writes(&auth.kind, name),
            _ => true,
        }
    }

    fn write(&self, export: &Export, options: &Chosen) -> Result<Output, String> {
        let inline = options.choice("variables") == "inline";
        let mut pages = Pages {
            by_folder: options.choice("split") == "folder",
            names: Names::default(),
            files: vec![],
        };
        let collections: Vec<Collection> =
            export.collections.iter().map(collection_to_model).collect();
        let together = Variables::of(export, &collections, inline);
        let mut filed = vec![];
        if together.clashes() {
            // The reader takes the env file of the nearest folder, so with one folder per collection each keeps
            // its own values.
            for (tree, collection) in export.collections.iter().zip(&collections) {
                let alone = Export {
                    collections: vec![tree.clone()],
                    ..export.clone()
                };
                let one = std::slice::from_ref(collection);
                let folder = pages.names.free("", &collection.name, "/");
                let variables = Variables::of(&alone, one, inline);
                filed.extend(pages.put(one, &variables, &folder)?);
            }
        } else {
            filed = pages.put(&collections, &together, "")?;
        }
        let mut omissions = vec![];
        for item in filed {
            let one = Omission {
                item,
                note: OmissionNote::RestClientSkipsEnvFiles,
            };
            if !omissions.contains(&one) {
                omissions.push(one);
            }
        }
        for tree in &export.collections {
            omissions::of_tree(tree, &mut omissions);
        }
        for (environment, doc, _) in flattened(export) {
            omissions::of_scope(&environment.id, &doc, &mut omissions);
        }
        if let Some(globals) = &export.globals {
            omissions::of_scope(GLOBALS, globals, &mut omissions);
        }
        Ok(Output {
            files: pages.files,
            omissions,
        })
    }
}

/// A line break in a name or value would become another line of the request.
fn one_line(text: &str) -> String {
    text.split(['\r', '\n'])
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The requests that go into one file.
struct Group<'a> {
    nodes: &'a [Node],
    inherited: Inherited,
    /// Folder holding the file, empty for the root.
    folder: String,
    name: String,
}

struct Pages {
    by_folder: bool,
    names: Names,
    files: Vec<OutFile>,
}

impl Pages {
    /// Returns the IDs of the holders whose variables are in the env file.
    fn put(
        &mut self,
        collections: &[Collection],
        variables: &Variables,
        folder: &str,
    ) -> Result<Vec<String>, String> {
        for (index, collection) in collections.iter().enumerate() {
            let group = Group {
                nodes: &collection.nodes,
                inherited: Inherited::of(collection),
                folder: folder.to_owned(),
                name: collection.name.clone(),
            };
            self.add(group, variables.head(index));
        }
        let files = variables.files(folder)?;
        let filed = match files.is_empty() {
            true => vec![],
            false => variables.filed().to_vec(),
        };
        self.files.extend(files);
        Ok(filed)
    }

    fn add(&mut self, group: Group, head: &str) {
        let mut requests = vec![];
        let mut apart = vec![];
        self.gather(group.nodes, &group.inherited, &mut requests, &mut apart);
        let inside = format!("{}{}/", group.folder, super::file_stem(&group.name));
        if !requests.is_empty() {
            let path = self.names.free(&group.folder, &group.name, ".http");
            let text = format!("{head}{}", requests.join("\n"));
            self.files.push(OutFile {
                path,
                bytes: text.into_bytes(),
            });
        }
        for (folder, inherited) in apart {
            let group = Group {
                nodes: &folder.nodes,
                inherited,
                folder: inside.clone(),
                name: folder.name.clone(),
            };
            self.add(group, head);
        }
    }

    // When split by folder, subfolders are left to their own files.
    fn gather<'a>(
        &self,
        nodes: &'a [Node],
        inherited: &Inherited,
        requests: &mut Vec<String>,
        apart: &mut Vec<(&'a Folder, Inherited)>,
    ) {
        for node in nodes {
            match node {
                Node::Item(item) => requests.push(request::text(item, inherited)),
                Node::Folder(folder) if self.by_folder => {
                    apart.push((folder, inherited.within(folder)));
                }
                Node::Folder(folder) => {
                    self.gather(&folder.nodes, &inherited.within(folder), requests, apart);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
