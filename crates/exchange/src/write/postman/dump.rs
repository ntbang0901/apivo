//! The ZIP Postman produces when exporting all data: one file per collection and environment, plus an index.

use s1post_store::Doc;
use serde_json::{Map, Value, json};

use super::{Converted, Part, pretty};
use crate::{
    Chosen,
    write::{Export, OutFile, Output, Writer},
};

pub struct DataDump;

impl Writer for DataDump {
    fn id(&self) -> &'static str {
        "postman-dump"
    }

    fn is_archive(&self) -> bool {
        true
    }

    fn holds(&self, doc: &Doc, pointer: &str) -> bool {
        super::holds(doc, pointer)
    }

    fn write(&self, export: &Export, _: &Chosen) -> Result<Output, String> {
        let converted = Converted::of(export);
        let mut files = vec![];
        let mut add = |path: String, value: &Value| {
            files.push(OutFile {
                path,
                bytes: pretty(value)?,
            });
            Ok::<_, String>(())
        };
        let mut index = Map::new();
        for (kind, parts) in [
            ("collection", &converted.collections),
            ("environment", &converted.environments),
        ] {
            let mut listed = Map::new();
            for Part { id, value, .. } in parts {
                add(format!("{kind}/{id}.json"), value)?;
                listed.insert(id.clone(), true.into());
            }
            index.insert(kind.into(), listed.into());
        }
        if let Some(globals) = &converted.globals {
            add("globals/globals.json".into(), globals)?;
        }
        if !files.is_empty() {
            let index = json!(index);
            files.push(OutFile {
                path: "archive.json".into(),
                bytes: pretty(&index)?,
            });
        }
        Ok(Output {
            files,
            omissions: converted.omissions,
        })
    }
}

#[cfg(test)]
mod tests {
    use s1post_store::{CollectionDoc, EnvironmentDoc, VariableDoc};

    use super::*;
    use crate::write::{
        Environment,
        testing::{collection, text, write},
    };

    #[test]
    fn a_dump_lists_what_it_holds() {
        let export = Export {
            workspace: "Kho".into(),
            collections: vec![collection("c-1", CollectionDoc::default(), vec![])],
            environments: vec![Environment {
                id: "e-1".into(),
                doc: EnvironmentDoc::default(),
                chosen: true,
            }],
            globals: Some(EnvironmentDoc {
                variables: vec![VariableDoc::new("a", "1")],
                ..EnvironmentDoc::default()
            }),
        };
        let output = write(&DataDump, &export, json!({}));
        let paths: Vec<&str> = output.files.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(
            paths,
            [
                "collection/c-1.json",
                "environment/e-1.json",
                "globals/globals.json",
                "archive.json"
            ]
        );
        let index: Value = serde_json::from_str(&text(&output, "archive.json")).unwrap();
        assert_eq!(
            index,
            json!({ "collection": { "c-1": true }, "environment": { "e-1": true } })
        );
    }
}
