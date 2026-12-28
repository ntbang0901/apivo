//! Exactly the YAML files s1post uses, zipped so importing them again loses nothing.

use std::{collections::HashSet, path::Path, sync::Arc};

use s1post_store::{AuthDoc, Doc, Tree, Workspace};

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
        let mut inside: HashSet<String> = export
            .environments
            .iter()
            .map(|one| one.id.clone())
            .collect();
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

/// Drop links to requests outside the file; the full copy still goes along.
fn portable(tree: &Tree, inside: &HashSet<String>, omissions: &mut Vec<Omission>) -> Tree {
    let mut doc = tree.doc.clone();
    let mut tell = |note: OmissionNote| {
        omissions.push(Omission {
            item: tree.id.clone(),
            note,
        });
    };
    let is_outside = |id: &str| !inside.contains(id);
    let auth = match doc.as_ref() {
        Doc::Collection(doc) => &doc.auth,
        Doc::Folder(doc) => &doc.auth,
        Doc::Request(doc) => &doc.auth,
        Doc::WebSocket(doc) => &doc.auth,
        Doc::Grpc(doc) => &doc.auth,
        Doc::Environment(_) | Doc::Dataset(_) | Doc::Mock(_) => &None,
    };
    if auth
        .as_ref()
        .and_then(AuthDoc::login_request)
        .is_some_and(is_outside)
    {
        tell(OmissionNote::LoginOutside);
    }
    if let Doc::Collection(doc) = doc.as_ref() {
        let runs = doc.runs.iter().filter_map(|run| run.environment.as_ref());
        // An empty string means running without an environment.
        let mut named = doc
            .environments
            .iter()
            .chain(runs)
            .filter(|id| !id.is_empty());
        if named.any(|id| is_outside(id)) {
            tell(OmissionNote::EnvironmentsOutside);
        }
    }
    let definition = match doc.as_ref() {
        Doc::Grpc(doc) => &doc.definition,
        Doc::Collection(doc) => &doc.grpc.definition,
        Doc::Folder(doc) => &doc.grpc.definition,
        _ => &None,
    };
    let beside: Vec<&str> = definition
        .iter()
        .flat_map(|definition| &definition.files)
        .map(String::as_str)
        .filter(|file| !file.contains("://"))
        .collect();
    if !beside.is_empty() {
        let names = beside.join(", ");
        tell(OmissionNote::ProtoFiles { names });
    }
    if let Doc::Request(request) = doc.as_ref() {
        for path in super::attached(&request.body) {
            tell(OmissionNote::Attachment { path: path.into() });
        }
        if request
            .link
            .as_ref()
            .is_some_and(|link| is_outside(&link.to))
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
    use s1post_store::{
        BodyDoc, BodyKind, CollectionDoc, EnvironmentDoc, GrpcDefinition, GrpcDoc, LinkDoc,
        PartDoc, PartKind, RequestDoc, VariableDoc,
    };
    use serde_json::json;

    use super::*;
    use crate::write::{
        Environment,
        testing::{collection, folder, request, socket, text, write},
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
    fn what_a_file_points_at_outside_itself_is_named() {
        let login = |to: &str| {
            Some(AuthDoc {
                kind: "loginRequest".into(),
                params: json!({ "request": to }).as_object().unwrap().clone(),
            })
        };
        let doc = CollectionDoc {
            name: "Kho".into(),
            auth: login("vao"),
            environments: vec!["thu".into()],
            ..CollectionDoc::default()
        };
        let call = RequestDoc {
            auth: login("noi-khac"),
            ..RequestDoc::default()
        };
        let children = vec![request("vao", RequestDoc::default()), request("goi", call)];
        let mut export = Export {
            collections: vec![collection("c", doc, children)],
            ..Export::default()
        };
        let named = |export: &Export| -> Vec<(String, OmissionNote)> {
            let notes = write(&Native, export, json!({})).omissions.into_iter();
            notes.map(|one| (one.item, one.note)).collect()
        };
        let login = ("goi".to_owned(), OmissionNote::LoginOutside);
        let environments = ("c".to_owned(), OmissionNote::EnvironmentsOutside);
        assert_eq!(named(&export), [environments, login.clone()]);
        export.environments = vec![Environment {
            id: "thu".into(),
            doc: EnvironmentDoc::default(),
            chosen: true,
        }];
        assert_eq!(named(&export), [login]);
    }

    #[test]
    fn proto_files_of_a_definition_are_said_to_stay_behind() {
        let definition = |files: &[&str]| {
            Some(GrpcDefinition {
                files: files.iter().map(|file| (*file).to_owned()).collect(),
                ..GrpcDefinition::default()
            })
        };
        let mut doc = CollectionDoc {
            name: "Kho".into(),
            ..CollectionDoc::default()
        };
        doc.grpc.definition = definition(&["proto/shop.proto", "https://a.test/x.proto"]);
        let call = GrpcDoc {
            definition: definition(&["https://a.test/y.proto"]),
            ..GrpcDoc::default()
        };
        let children = vec![Tree {
            id: "goi".into(),
            doc: Arc::new(Doc::Grpc(Box::new(call))),
            children: vec![],
        }];
        let export = Export {
            collections: vec![collection("c", doc, children)],
            ..Export::default()
        };
        let notes = write(&Native, &export, json!({})).omissions;
        let note = OmissionNote::ProtoFiles {
            names: "proto/shop.proto".into(),
        };
        assert_eq!(
            notes,
            [Omission {
                item: "c".into(),
                note
            }]
        );
    }

    #[test]
    fn a_websocket_travels_whole() {
        let doc = CollectionDoc {
            name: "Kho".into(),
            ..CollectionDoc::default()
        };
        let export = Export {
            collections: vec![collection("c", doc, vec![socket("ws")])],
            ..Export::default()
        };
        let output = write(&Native, &export, json!({}));
        let file = text(&output, "collections/kho/gia-truc-tiep.yaml");
        assert!(file.contains("kind: websocket"), "{file}");
        assert!(file.contains("wss://gia.vn/ws"), "{file}");
        assert_eq!(output.omissions, []);
    }

    #[test]
    fn a_file_attached_twice_is_mentioned_once() {
        let photo = || PartDoc {
            kind: PartKind::File,
            files: vec!["/anh/bia.png".into(), "/anh/lung.png".into()],
            ..PartDoc::default()
        };
        let doc = RequestDoc {
            body: BodyDoc {
                kind: BodyKind::Multipart,
                parts: vec![photo(), photo()],
                ..BodyDoc::default()
            },
            ..RequestDoc::default()
        };
        let export = Export {
            collections: vec![collection(
                "c",
                CollectionDoc::default(),
                vec![request("r", doc)],
            )],
            ..Export::default()
        };
        assert_eq!(write(&Native, &export, json!({})).omissions.len(), 2);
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
