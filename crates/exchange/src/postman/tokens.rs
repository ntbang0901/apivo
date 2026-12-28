//! OAuth tokens pasted into a collection. Each is someone's live token, so it must not sit in workspace files:
//! the value moves into a secret variable, leaving only the variable name.

use s1post_core::{Auth, Variable};
use s1post_model::{Collection, Node};
use serde_json::Value;

use crate::{Beside, Bundle};

const PARAM: &str = "accessToken";
const NAME: &str = "oauth_token";

pub(super) fn hide(model: &mut Collection, beside: &dyn Beside, bundle: &mut Bundle) {
    let mut taken = beside.environment_variables();
    let environments = bundle.environments.iter().flat_map(|one| &one.variables);
    taken.extend(environments.map(|one| one.name.clone()));
    taken.extend(model.variables.iter().map(|one| one.key.clone()));
    let mut found: Vec<(String, String)> = vec![];
    let mut hide = |auth: Option<&mut Auth>| {
        let Some(auth) = auth.filter(|auth| auth.kind == "oauth2") else {
            return;
        };
        let Some(Value::String(token)) = auth.params.get_mut(PARAM) else {
            return;
        };
        if token.trim().is_empty() || token.contains("{{") {
            return;
        }
        let known = found.iter().find(|(_, value)| value == token);
        let name = match known {
            Some((name, _)) => name.clone(),
            None => {
                let name = free_name(&taken);
                taken.push(name.clone());
                found.push((name.clone(), token.clone()));
                name
            }
        };
        *token = format!("{{{{{name}}}}}");
    };
    hide(model.auth.as_mut());
    let mut nodes: Vec<&mut Node> = model.nodes.iter_mut().collect();
    while let Some(node) = nodes.pop() {
        match node {
            Node::Folder(folder) => {
                hide(folder.auth.as_mut());
                nodes.extend(&mut folder.nodes);
            }
            Node::Item(item) => hide(item.request.auth.as_mut()),
        }
    }
    for (name, token) in found {
        bundle.note(
            model.name.clone(),
            format!(
                "the pasted OAuth token was moved into the secret variable {name}, so it is not \
                 stored in workspace files",
            ),
        );
        model.variables.push(Variable {
            kind: Some("secret".into()),
            ..Variable::new(name, token)
        });
    }
}

fn free_name(taken: &[String]) -> String {
    let is_free = |name: &String| !taken.contains(name);
    let numbered = (2..).map(|count| format!("{NAME}_{count}"));
    let mut names = std::iter::once(NAME.to_owned()).chain(numbered);
    names.find(is_free).unwrap_or_else(|| NAME.to_owned())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn auth(token: &str) -> Value {
        json!({ "type": "oauth2", "oauth2": [
            { "key": "accessToken", "value": token }, { "key": "clientId", "value": "app" },
        ] })
    }

    #[test]
    fn a_pasted_token_becomes_a_secret_variable() {
        let mut model = Collection::from_value(&json!({
            "info": { "name": "Đơn 🛒" },
            "variable": [{ "key": "oauth_token", "value": "của người dùng" }],
            "auth": auth("song-1"),
            "item": [
                { "name": "F", "auth": auth("song-1"), "item": [
                    { "name": "A", "request": { "url": "/", "auth": auth("song-2") } },
                    { "name": "B", "request": { "url": "/", "auth": auth("{{t}}") } },
                    { "name": "C", "request": { "url": "/", "auth": auth("") } },
                ] },
            ],
        }))
        .unwrap();
        let mut bundle = Bundle::default();
        hide(&mut model, &crate::Alone, &mut bundle);
        let text = model.to_value().to_string();
        assert_eq!(text.matches("song-1").count(), 1, "{text}");
        assert_eq!(text.matches("{{oauth_token_2}}").count(), 2);
        assert_eq!(text.matches("{{oauth_token_3}}").count(), 1);
        let added = &model.variables[1..];
        assert!(
            added
                .iter()
                .all(|one| one.kind.as_deref() == Some("secret"))
        );
        assert_eq!(bundle.notes.len(), 2);
        assert!(!format!("{:?}", bundle.notes).contains("song"));
    }
}
