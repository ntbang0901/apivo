//! File `.http` cho JetBrains HTTP Client và REST Client của VS Code.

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
        // Ví dụ và proxy riêng không được ghi, script và bảng kiểm tra chung của collection và folder
        // cũng vậy.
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
            // Trình đọc lấy file env ở thư mục gần nhất, nên mỗi collection một thư mục thì mỗi bên giữ
            // được giá trị của mình.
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

/// Xuống dòng trong tên hay giá trị sẽ thành một dòng khác của request.
fn one_line(text: &str) -> String {
    text.split(['\r', '\n'])
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Những request sẽ nằm chung một file.
struct Group<'a> {
    nodes: &'a [Node],
    inherited: Inherited,
    /// Thư mục chứa file, trống là thư mục gốc.
    folder: String,
    name: String,
}

struct Pages {
    by_folder: bool,
    names: Names,
    files: Vec<OutFile>,
}

impl Pages {
    /// Trả về ID của những nơi có biến nằm trong file env.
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

    /// Chia theo folder thì folder con để lại cho file riêng.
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
