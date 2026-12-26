//! Đúng những file YAML mà s1post dùng, gói thành ZIP để nhập lại không mất gì.

use std::{collections::HashSet, path::Path, sync::Arc};

use s1post_store::{Doc, Tree, Workspace};

mod secrets;

use super::{Export, Omission, OmissionNote, OutFile, Output, Writer};
use crate::Chosen;

pub struct Native;

impl Writer for Native {
    fn id(&self) -> &'static str {
        "s1post"
    }

    fn is_archive(&self) -> bool {
        true
    }

    fn write(&self, export: &Export, _: &Chosen) -> Result<Output, String> {
        let mut omissions = vec![];
        let mut inside = HashSet::new();
        for tree in &export.collections {
            tree.visit(&mut |one| {
                inside.insert(one.id.clone());
            });
        }
        let collections = export
            .collections
            .iter()
            .map(|tree| portable(tree, &inside, &mut omissions))
            .collect();
        let environments = export
            .environments
            .iter()
            .map(|one| Tree {
                id: one.id.clone(),
                doc: Arc::new(Doc::Environment(one.doc.clone())),
                children: vec![],
            })
            .collect();
        let globals = export.globals.clone().map(Doc::Environment);
        let files = Workspace::files_of(collections, environments, globals.as_ref())
            .map_err(|error| error.to_string())?;
        let mut files: Vec<OutFile> = files
            .into_iter()
            .map(|(path, text)| OutFile {
                path: slashed(&path),
                bytes: text.into_bytes(),
            })
            .collect();
        files.sort_by(|a, b| a.path.cmp(&b.path));
        secrets::put_back(&mut files, export)?;
        Ok(Output { files, omissions })
    }
}

/// Liên kết tới request không nằm trong file thì bỏ, bản đầy đủ vẫn đi theo.
fn portable(tree: &Tree, inside: &HashSet<String>, omissions: &mut Vec<Omission>) -> Tree {
    let mut doc = tree.doc.clone();
    if let Doc::Request(request) = doc.as_ref() {
        let mut tell = |note: OmissionNote| {
            omissions.push(Omission {
                item: tree.id.clone(),
                note,
            });
        };
        for path in super::attached(&request.body) {
            tell(OmissionNote::Attachment { path: path.into() });
        }
        if request
            .link
            .as_ref()
            .is_some_and(|link| !inside.contains(&link.to))
        {
            tell(OmissionNote::LinkOutside);
            if let Doc::Request(request) = Arc::make_mut(&mut doc) {
                request.link = None;
            }
        }
    }
    Tree {
        id: tree.id.clone(),
        doc,
        children: tree
            .children
            .iter()
            .map(|child| portable(child, inside, omissions))
            .collect(),
    }
}

fn slashed(path: &Path) -> String {
    let parts: Vec<_> = path.iter().map(|part| part.to_string_lossy()).collect();
    parts.join("/")
}

#[cfg(test)]
mod tests {
    use s1post_store::{CollectionDoc, EnvironmentDoc, LinkDoc, RequestDoc, VariableDoc};
    use serde_json::json;

    use super::*;
    use crate::write::{
        Environment,
        testing::{collection, folder, request, text, write},
    };

    fn linked(id: &str, to: &str) -> Tree {
        let doc = RequestDoc {
            name: id.into(),
            url: "https://a.vn".into(),
            link: Some(LinkDoc {
                to: to.into(),
                own: vec![],
            }),
            ..RequestDoc::default()
        };
        request(id, doc)
    }

    #[test]
    fn the_files_are_the_ones_the_workspace_itself_would_hold() {
        let doc = CollectionDoc {
            name: "Cửa hàng".into(),
            ..CollectionDoc::default()
        };
        let origin = request(
            "goc",
            RequestDoc {
                name: "Gốc".into(),
                url: "https://a.vn".into(),
                ..RequestDoc::default()
            },
        );
        let children = vec![
            folder("f", "Đơn", vec![origin]),
            linked("theo", "goc"),
            linked("lac", "o-ngoai"),
        ];
        let export = Export {
            workspace: "Kho".into(),
            collections: vec![collection("c", doc, children)],
            environments: vec![Environment {
                id: "e".into(),
                doc: EnvironmentDoc {
                    name: "Thử".into(),
                    ..EnvironmentDoc::default()
                },
                chosen: true,
            }],
            globals: Some(EnvironmentDoc {
                name: "Globals".into(),
                variables: vec![VariableDoc::new("a", "1")],
                ..EnvironmentDoc::default()
            }),
        };
        let output = write(&Native, &export, json!({}));
        let paths: Vec<&str> = output.files.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(
            paths,
            [
                "collections/cua-hang/collection.yaml",
                "collections/cua-hang/don/folder.yaml",
                "collections/cua-hang/don/goc.yaml",
                "collections/cua-hang/lac.yaml",
                "collections/cua-hang/theo.yaml",
                "environments/thu.yaml",
                "globals.yaml",
            ]
        );
        assert!(text(&output, "collections/cua-hang/theo.yaml").contains("to: goc"));
        assert!(!text(&output, "collections/cua-hang/lac.yaml").contains("link"));
        assert_eq!(output.omissions[0].item, "lac");
        assert_eq!(output.omissions.len(), 1);
        assert_eq!(write(&Native, &export, json!({})), output);
    }
}
