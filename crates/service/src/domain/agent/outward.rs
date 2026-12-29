//! The one door everything an agent reads goes through. It learns every secret this workspace knows
//! and covers each of them, in whatever encoding.

use apivo_agent::COVERED;
use apivo_runner::{MASK, Redactor};
use apivo_store::{Doc, StoreError, Workspace, collection_to_model};
use serde_json::Value;

use crate::{ApiError, ctx::Ctx, domain::compare, values::Layer};

pub(super) struct Outward {
    redactor: Redactor,
}

struct Sources {
    layers: Vec<Vec<Layer>>,
    collections: Vec<apivo_model::Collection>,
    /// Sign-in names typed straight into an authorization.
    logins: Vec<String>,
}

fn sources(files: &mut Workspace) -> Result<Sources, StoreError> {
    let mut layers = vec![vec![Layer::globals(files)]];
    for id in files.environments().to_vec() {
        layers.push(Layer::environments(files, &id));
    }
    let mut collections = vec![];
    for id in files.collections().to_vec() {
        layers.extend(Layer::read(files, &id).map(|layer| vec![layer]));
        if let Ok(tree) = files.tree(&id) {
            collections.push(collection_to_model(&tree));
        }
    }
    let logins = files
        .entries()
        .filter_map(|entry| serde_json::to_value(entry.doc.as_ref()).ok())
        .filter_map(|doc| doc["auth"]["username"].as_str().map(str::to_owned))
        .filter(|name| !name.contains("{{"))
        .collect();
    Ok(Sources {
        layers,
        collections,
        logins,
    })
}

impl Outward {
    pub async fn new(ctx: &Ctx) -> Result<Self, ApiError> {
        let found = ctx.files(sources).await?;
        let key = ctx.app.vault_key_unused().await.ok().flatten();
        ctx.blocking(move |ctx| {
            let mut redactor = Redactor::new();
            for collection in &found.collections {
                redactor.learn_collection(collection);
            }
            for name in &found.logins {
                redactor.hide_encoded(name);
            }
            for layers in &found.layers {
                let scope = ctx.stack(layers)?;
                for variable in &scope.values {
                    redactor.learn_variable(variable);
                    if let (Some("secret"), Some(text)) =
                        (variable.kind.as_deref(), variable.value.as_str())
                    {
                        redactor.hide_encoded(text);
                    }
                }
            }
            let workspace = ctx.space()?.id.clone();
            if let Some(key) = &key {
                for item in ctx.db().vault_items()? {
                    if let Ok(Some(value)) = ctx.db().vault_value(key, &item.id) {
                        redactor.hide_encoded(&value);
                    }
                }
            }
            if let Ok(key) = ctx.app.key() {
                for token in ctx.db().tokens(&workspace)? {
                    if let Ok(Some(sealed)) = ctx.db().token_value(key, &workspace, &token.id) {
                        learn_strings(&mut redactor, &sealed);
                    }
                }
            }
            let jar = ctx.space()?.cookies(&ctx.app)?.to_json();
            learn_cookies(&mut redactor, &jar);
            Ok(Self { redactor })
        })
        .await
    }

    /// Covers known secrets and leaves the rest as written.
    pub fn text(&self, text: &str) -> String {
        let shown = self.redactor.known(text);
        match *shown == *text {
            true => text.to_owned(),
            false => shown.replace(MASK, COVERED),
        }
    }

    /// For content a server sent: also covers fields named like a secret, whose value nobody knows.
    pub fn server(&self, text: &str) -> String {
        let shown = self.redactor.body(text);
        match shown == text {
            true => shown,
            false => shown.replace(MASK, COVERED),
        }
    }

    pub fn header(&self, name: &str, value: &str) -> String {
        let shown = self.redactor.field(name, value);
        match shown == value {
            true => shown,
            false => shown.replace(MASK, COVERED),
        }
    }

    pub fn value(&self, value: Value) -> Value {
        match value {
            Value::String(text) => Value::String(self.text(&text)),
            Value::Array(items) => items.into_iter().map(|item| self.value(item)).collect(),
            Value::Object(fields) => Value::Object(
                fields
                    .into_iter()
                    .map(|(name, value)| (self.text(&name), self.value(value)))
                    .collect(),
            ),
            other => other,
        }
    }

    /// An item's content, with secrets typed into it covered as well as known ones.
    pub fn doc(&self, doc: &Doc) -> Result<Value, ApiError> {
        let mut value = serde_json::to_value(doc)?;
        compare::cover_value(&mut value);
        cover_masks(&mut value);
        Ok(self.value(value))
    }
}

/// `compare` masks with its own sign; agents read one sign everywhere.
fn cover_masks(value: &mut Value) {
    match value {
        Value::String(text) if text.contains(MASK) => *text = text.replace(MASK, COVERED),
        Value::Array(items) => items.iter_mut().for_each(cover_masks),
        Value::Object(fields) => fields.values_mut().for_each(cover_masks),
        _ => {}
    }
}

fn learn_strings(redactor: &mut Redactor, json: &str) {
    fn walk(redactor: &mut Redactor, name: &str, value: &Value) {
        match value {
            Value::String(text) if name.contains("token") || name.contains("secret") => {
                redactor.hide_encoded(text);
            }
            Value::Array(items) => items.iter().for_each(|item| walk(redactor, name, item)),
            Value::Object(fields) => fields
                .iter()
                .for_each(|(name, value)| walk(redactor, &name.to_lowercase(), value)),
            _ => {}
        }
    }
    match serde_json::from_str::<Value>(json) {
        Ok(value) => walk(redactor, "", &value),
        Err(_) => redactor.hide_encoded(json),
    }
}

fn learn_cookies(redactor: &mut Redactor, jar: &Value) {
    match jar {
        Value::Array(items) => items.iter().for_each(|item| learn_cookies(redactor, item)),
        Value::Object(fields) => {
            if let Some(value) = fields.get("value").and_then(Value::as_str) {
                redactor.hide_encoded(value);
            }
            fields.values().for_each(|one| learn_cookies(redactor, one));
        }
        _ => {}
    }
}
