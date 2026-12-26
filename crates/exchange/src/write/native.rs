//! Đúng những file YAML mà s1post dùng, gói thành ZIP để nhập lại không mất gì.

use std::{collections::HashSet, fs, path::Path, sync::Arc};

use s1post_store::{Doc, GLOBALS, Place, StoreError, Tree, Workspace};

mod secrets;

use super::{Export, Omission, OutFile, Output, Writer};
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
        let failed = |error: StoreError| error.to_string();
        let mut omissions = vec![];
        let mut inside = HashSet::new();
        for tree in &export.collections {
            tree.visit(&mut |one| {
                inside.insert(one.id.clone());
            });
        }
        let collections: Vec<Tree> = export
            .collections
            .iter()
            .map(|tree| portable(tree, &inside, &mut omissions))
            .collect();
        let environments: Vec<Tree> = export
            .environments
            .iter()
            .map(|one| Tree {
                id: one.id.clone(),
                doc: Arc::new(Doc::Environment(one.doc.clone())),
                children: vec![],
            })
            .collect();
        // Ghi vào một workspace tạm, để file ra đúng như app ghi.
        let home = tempfile::tempdir().map_err(|error| error.to_string())?;
        let mut workspace = Workspace::create(home.path(), "export").map_err(failed)?;
        for trees in [&collections, &environments] {
            workspace
                .insert_all(trees, &Place::default())
                .map_err(failed)?;
        }
        if let Some(globals) = &export.globals {
            let doc = Doc::Environment(globals.clone());
            workspace.save(GLOBALS, doc, None).map_err(failed)?;
        }
        let mut files = vec![];
        for path in Workspace::own_paths(home.path()) {
            // Manifest mang ID ngẫu nhiên của workspace tạm, và phần nhập không cần tới nó.
            if path.file_name().is_some_and(|name| name != "s1post.yaml") {
                gather(home.path(), &path, &mut files).map_err(|error| error.to_string())?;
            }
        }
        files.sort_by(|a, b| a.path.cmp(&b.path));
        secrets::put_back(&mut files, export)?;
        Ok(Output { files, omissions })
    }
}

/// Liên kết tới request không nằm trong file thì bỏ, bản đầy đủ vẫn đi theo.
fn portable(tree: &Tree, inside: &HashSet<String>, omissions: &mut Vec<Omission>) -> Tree {
    let mut doc = tree.doc.clone();
    if let Doc::Request(request) = doc.as_ref() {
        let mut tell = |text: String| {
            omissions.push(Omission {
                item: tree.id.clone(),
                text,
            });
        };
        for path in super::attached(&request.body) {
            tell(format!(
                "file đính kèm chỉ ghi đường dẫn “{path}”, nội dung không nằm trong file xuất"
            ));
        }
        if request
            .link
            .as_ref()
            .is_some_and(|link| !inside.contains(&link.to))
        {
            tell(
                "liên kết không đi theo vì request gốc không nằm trong file; file chứa bản đầy đủ"
                    .into(),
            );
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

fn gather(root: &Path, path: &Path, files: &mut Vec<OutFile>) -> std::io::Result<()> {
    if path.is_dir() {
        for entry in fs::read_dir(path)? {
            gather(root, &entry?.path(), files)?;
        }
    } else {
        let name = path.strip_prefix(root).unwrap_or(path);
        let parts: Vec<_> = name.iter().map(|part| part.to_string_lossy()).collect();
        files.push(OutFile {
            path: parts.join("/"),
            bytes: fs::read(path)?,
        });
    }
    Ok(())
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
