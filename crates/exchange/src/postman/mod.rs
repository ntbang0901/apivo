//! Everything exported in the Postman formats.

mod dump;
mod folder;
mod mock;
mod review;
mod scope;
mod tokens;
mod v1;

use s1post_model::{Collection, ModelError, Node, UrlDef};
use s1post_store::collection_from_model;
use serde_json::Value;

use crate::{
    Beside, Bundle, Chosen, Format, Source, Unreadable,
    text::{after_key, decode, top_keys},
};

pub use dump::DataDump;
pub use folder::FolderCollection;
pub use mock::{PostmanMock, postman_mocks};
pub use scope::PostmanScope;

/// Collection v2.1, v2.0 and v1, including the `{"collection": …}` wrapper of the Postman API.
pub struct PostmanCollection;

impl Format for PostmanCollection {
    fn id(&self) -> &'static str {
        "postman"
    }

    fn name(&self) -> &'static str {
        "Postman"
    }

    fn recognizes(&self, source: &Source) -> bool {
        let text = decode(source.bytes);
        let keys = top_keys(&text);
        let has = |key: &str| keys.contains(&key);
        has("item") && !has("openapi")
            || has("info") && source.head().contains("schema.getpostman.com")
            || has("collection") && is_wrapped(&text)
            || is_v1(&keys)
    }

    fn read(&self, source: &Source, _: &Chosen, beside: &dyn Beside) -> Result<Bundle, Unreadable> {
        let mut bundle = Bundle::default();
        read_collection(&json(source.bytes)?, beside, &mut bundle)?;
        Ok(bundle)
    }
}

/// `collection` is also a common key in other apps' files, so look inside as well.
fn is_wrapped(text: &str) -> bool {
    let keys = top_keys(after_key(text, "collection"));
    keys.contains(&"info") || keys.contains(&"item") || is_v1(&keys)
}

fn is_v1(keys: &[&str]) -> bool {
    let has = |key: &str| keys.contains(&key);
    has("requests") && (has("order") || has("folders") || has("folders_order"))
}

/// Read a collection of any version into `bundle`.
fn read_collection(
    value: &Value,
    beside: &dyn Beside,
    bundle: &mut Bundle,
) -> Result<(), Unreadable> {
    let inner = value.get("collection").unwrap_or(value);
    let model = if inner.get("requests").is_some() && inner.get("item").is_none() {
        Collection::from_value(&v1::upgrade(inner))
    } else {
        Collection::from_value(value)
    };
    let mut model = model.map_err(unreadable)?;
    settle(&mut model);
    tokens::hide(&mut model, beside, bundle);
    review::review(&model, bundle);
    bundle.collections.push(collection_from_model(&model));
    Ok(())
}

/// A few rare notations the common reader misses; skipping them would lose data or leak secrets.
fn settle(model: &mut Collection) {
    for variable in &mut model.variables {
        // Newer exports mark secret variables with this key instead of `type`.
        if variable.extra.get("secret") == Some(&Value::Bool(true)) {
            variable.kind = Some("secret".into());
        }
    }
    let mut nodes: Vec<&mut Node> = model.nodes.iter_mut().collect();
    while let Some(node) = nodes.pop() {
        match node {
            Node::Folder(folder) => nodes.extend(&mut folder.nodes),
            Node::Item(item) => {
                // Some tools split the URL at a `://` inside the query, turning each param into two.
                let url = &mut item.request.url;
                if url.protocol.as_ref().is_some_and(|name| name.contains('?')) {
                    url.query.clear();
                    *url = UrlDef {
                        variables: url.variables.clone(),
                        ..UrlDef::parse(&url.text())
                    };
                }
                for response in &mut item.responses {
                    let Some(body @ Value::Object(_)) = response.get_mut("body") else {
                        continue;
                    };
                    *body = match body.get("raw") {
                        Some(raw @ Value::String(_)) => raw.clone(),
                        _ => format!("{body:#}").into(),
                    };
                }
            }
        }
    }
}

fn json(bytes: &[u8]) -> Result<Value, Unreadable> {
    serde_json::from_str(&decode(bytes)).map_err(|error| unreadable(error.into()))
}

fn unreadable(error: ModelError) -> Unreadable {
    let at = match &error {
        ModelError::Json(error) => Some((error.line(), error.column())),
        ModelError::Shape(_) => None,
    };
    Unreadable {
        message: match at {
            Some(_) => {
                "the file is not valid JSON, it may be truncated or edited by hand incorrectly"
                    .into()
            }
            None => error.to_string(),
        },
        at,
    }
}

#[cfg(test)]
mod round_trip;
#[cfg(test)]
mod tests;
