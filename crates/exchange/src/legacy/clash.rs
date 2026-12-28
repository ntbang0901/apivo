//! Environments override collections. If a secret read from a file sits in a variable named like an environment variable
//! of the workspace, the app would send the user's value to the server written in a stranger's file.

use std::{collections::HashSet, sync::Arc};

use s1post_store::{Doc, EnvironmentDoc, Tree, VariableDoc};
use serde_json::Value;

use super::{report::listed, rewrite::rewrite, variables::Variables};
use crate::{
    Beside, Bundle,
    uses::{Scopes, Use, in_script, in_template, renamed},
};

/// Old and new name of a variable.
type Rename = (String, String);

/// A secret variable named like an environment variable of the target gets another name, everywhere it is used.
/// Call before writing the notes that mention variable names.
pub fn avoid_environments(bundle: &mut Bundle, variables: &mut Variables, beside: &dyn Beside) {
    let taken: HashSet<String> = beside.environment_variables().into_iter().collect();
    let mut told: Vec<String> = vec![];
    for tree in &mut bundle.collections {
        let renames = new_names(tree, &taken);
        if renames.is_empty() {
            continue;
        }
        let scopes = Scopes {
            collection: true,
            ..Scopes::default()
        };
        rename_collection_variables(tree, &mut bundle.environments, &renames, scopes);
        rename_variables(&mut variables.list, &renames);
        for (_, name) in &mut variables.secrets {
            rename(name, &renames);
        }
        told.extend(renames.iter().map(|(old, new)| format!("{old} to {new}")));
    }
    if !told.is_empty() {
        bundle.note(
            "",
            format!(
                "The workspace already has environment variables named like secret variables in this file. Environments override \
                collections, so the app renamed the file's variables to avoid sending the wrong values: {}",
                listed(&told)
            ),
        );
    }
}

/// Renames variables of a collection wherever they are used: text, scripts, its variable table and
/// those of the environments coming with it. No new name may equal an old one, as pairs go in turn.
pub fn rename_collection_variables(
    tree: &mut Tree,
    environments: &mut [EnvironmentDoc],
    renames: &[(String, String)],
    scopes: Scopes,
) {
    let in_text = |text: &str| replaced(text, renames, in_template);
    let in_code = |code: &str| {
        replaced(code, renames, |code, name| {
            in_script(code, name, scopes).uses
        })
    };
    rewrite(tree, &in_text, &in_code);
    if let Doc::Collection(doc) = Arc::make_mut(&mut tree.doc) {
        rename_variables(&mut doc.variables, renames);
    }
    for environment in environments {
        rename_variables(&mut environment.variables, renames);
    }
}

fn new_names(tree: &Tree, taken: &HashSet<String>) -> Vec<Rename> {
    let Doc::Collection(doc) = tree.doc.as_ref() else {
        return vec![];
    };
    let mut used: HashSet<String> = doc.variables.iter().map(|one| one.name.clone()).collect();
    let clashing = doc.variables.iter().filter(|one| one.secret);
    clashing
        .filter(|one| taken.contains(&one.name))
        .filter_map(|one| {
            let free = (2..)
                .map(|number| format!("{}_{number}", one.name))
                .find(|name| !taken.contains(name) && !used.contains(name))?;
            used.insert(free.clone());
            Some((one.name.clone(), free))
        })
        .collect()
}

fn replaced(
    text: &str,
    renames: &[Rename],
    find: impl Fn(&str, &str) -> Vec<Use>,
) -> Option<String> {
    renames
        .iter()
        .fold(None, |known: Option<String>, (old, new)| {
            let text = known.as_deref().unwrap_or(text);
            let uses = find(text, old);
            if uses.is_empty() {
                return known;
            }
            Some(renamed(text, &uses, new))
        })
}

fn rename(name: &mut String, renames: &[Rename]) {
    if let Some((_, new)) = renames.iter().find(|(old, _)| old == name) {
        name.clone_from(new);
    }
}

fn rename_variables(variables: &mut [VariableDoc], renames: &[Rename]) {
    for one in variables {
        rename(&mut one.name, renames);
        if let Some(Value::String(text)) = &mut one.value
            && let Some(new) = replaced(text, renames, in_template)
        {
            *text = new;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{io, sync::Arc};

    use s1post_store::{AuthDoc, CollectionDoc, ExampleDoc, Field, RequestDoc};
    use serde_json::json;

    use super::*;

    struct Taken(&'static [&'static str]);

    impl Beside for Taken {
        fn read(&self, _: &str) -> io::Result<Vec<u8>> {
            Err(io::ErrorKind::NotFound.into())
        }

        fn environment_variables(&self) -> Vec<String> {
            self.0.iter().map(|name| (*name).to_owned()).collect()
        }
    }

    fn secret(name: &str, value: &str) -> VariableDoc {
        VariableDoc {
            secret: true,
            ..VariableDoc::new(name, value)
        }
    }

    fn bundle() -> Bundle {
        let mut request = RequestDoc {
            url: "{{host}}/a?k={{token}}".into(),
            headers: vec![Field::new("Authorization", "Bearer {{ token | base64 }}")],
            auth: Some(AuthDoc {
                kind: "bearer".into(),
                params: [("token".to_owned(), json!("{{token}}"))]
                    .into_iter()
                    .collect(),
            }),
            ..RequestDoc::default()
        };
        request.body.text = r#"{"token": "{{token}}", "x": "token"}"#.into();
        request.scripts.before_request =
            "pm.collectionVariables.set('token', 'token');\npm.variables.replaceIn(\"{{token}}\");"
                .into();
        request.examples = vec![ExampleDoc {
            request: Some(s1post_store::ExampleRequest {
                url: "{{host}}/b?k={{token}}".into(),
                ..s1post_store::ExampleRequest::default()
            }),
            ..ExampleDoc::default()
        }];
        let child = Tree {
            id: "r".into(),
            doc: Arc::new(Doc::Request(Box::new(request))),
            children: vec![],
        };
        let variables = vec![
            VariableDoc::new("host", "http://a.test"),
            VariableDoc::new("cookie", "t={{token}}"),
            secret("token", "kín"),
            secret("token_2", "khác"),
            secret("pin", "9"),
        ];
        Bundle {
            collections: vec![Tree {
                id: "c".into(),
                doc: Arc::new(Doc::Collection(CollectionDoc {
                    variables,
                    ..CollectionDoc::default()
                })),
                children: vec![child],
            }],
            environments: vec![EnvironmentDoc {
                variables: vec![
                    secret("token", "của qa"),
                    VariableDoc::new("a", "{{token}}"),
                ],
                ..EnvironmentDoc::default()
            }],
            ..Bundle::default()
        }
    }

    #[test]
    fn a_secret_named_like_an_environment_variable_is_renamed_everywhere() {
        let mut bundle = bundle();
        let mut variables = Variables::default();
        variables.secret("token", "kín");
        avoid_environments(
            &mut bundle,
            &mut variables,
            &Taken(&["token", "token_3", "host"]),
        );

        let Doc::Collection(collection) = bundle.collections[0].doc.as_ref() else {
            panic!("expected a collection");
        };
        let named: Vec<(&str, &str)> = collection
            .variables
            .iter()
            .map(|one| (&*one.name, one.value.as_ref().unwrap().as_str().unwrap()))
            .collect();
        assert_eq!(
            named,
            [
                ("host", "http://a.test"),
                ("cookie", "t={{token_4}}"),
                ("token_4", "kín"),
                ("token_2", "khác"),
                ("pin", "9")
            ]
        );
        let Doc::Request(doc) = bundle.collections[0].children[0].doc.as_ref() else {
            panic!("expected a request");
        };
        assert_eq!(doc.url, "{{host}}/a?k={{token_4}}");
        assert_eq!(
            doc.headers[0].value.as_deref(),
            Some("Bearer {{ token_4 | base64 }}")
        );
        assert_eq!(doc.auth.as_ref().unwrap().params["token"], "{{token_4}}");
        assert_eq!(doc.body.text, r#"{"token": "{{token_4}}", "x": "token"}"#);
        assert_eq!(
            doc.scripts.before_request,
            "pm.collectionVariables.set('token_4', 'token');\npm.variables.replaceIn(\"{{token_4}}\");"
        );
        let example = doc.examples[0].request.as_ref().unwrap();
        assert_eq!(example.url, "{{host}}/b?k={{token_4}}");
        // The environment coming with the file is made to override that very variable.
        let own = &bundle.environments[0].variables;
        assert_eq!(own[0].name, "token_4");
        assert_eq!(own[1].value, Some("{{token_4}}".into()));
        assert_eq!(
            variables.secrets,
            [("kín".to_owned(), "token_4".to_owned())]
        );
        assert_eq!(bundle.notes.len(), 1);
        assert!(bundle.notes[0].text.contains("token to token_4"));
    }

    #[test]
    fn nothing_changes_when_no_secret_shares_a_name() {
        let mut bundle = bundle();
        let before = bundle.collections[0].clone();
        avoid_environments(
            &mut bundle,
            &mut Variables::default(),
            &Taken(&["host", "cookie", "a"]),
        );
        assert_eq!(bundle.collections[0], before);
        assert!(bundle.notes.is_empty());
    }
}
