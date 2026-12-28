//! Substitutes a document that is not an HTTP request, the same way a request is: vault, questions,
//! functions, responses of other requests.

use std::sync::Arc;

use s1post_core::{Auth, WireUrl};
use s1post_http::Barred;
use s1post_model::{Collection, Param, RequestDef};
use serde_json::{Map, Value};

use crate::{
    Listener, PlanError, RunOptions, Runner, VaultSecret, allows,
    item::Turn,
    plan::{self, Plan},
    run::start,
    vault::machine,
};

pub struct FilledDoc {
    /// The input document with every string substituted. Keys and other values are unchanged.
    pub doc: Value,
    /// Variables, vault items and questions that could not be replaced. They stay as `{{name}}` in `doc`.
    pub missing: Vec<String>,
    pub items: Items,
}

/// Vault items that gave a value, so they are not sent to hosts that are not allowed.
#[derive(Default)]
pub struct Items(pub(crate) Vec<VaultSecret>);

impl Items {
    pub(crate) fn new(items: Vec<VaultSecret>) -> Self {
        Self(items)
    }

    pub fn check(&self, url: &WireUrl) -> Result<(), Barred> {
        match self.0.iter().find(|secret| !allows(&secret.hosts, url)) {
            Some(secret) => Err(Barred {
                secret: secret.name.clone(),
                host: machine(url),
                redirected: false,
            }),
            None => Ok(()),
        }
    }
}

impl Runner {
    /// Substitutes every string of `doc` with what the request chosen in `options` sees. The top-level
    /// `auth` key is treated as an auth configuration.
    pub async fn fill(
        &self,
        collection: &Collection,
        options: RunOptions,
        mut doc: Value,
        listener: Arc<dyn Listener>,
    ) -> Result<FilledDoc, String> {
        let plan = Plan::new(collection);
        let (order, _) =
            plan::select(&plan, &options.selection).map_err(|error| error.to_string())?;
        let at = *order.first().ok_or_else(|| PlanError::Empty.to_string())?;
        let session = self.session(plan, &options, listener);
        let step = &session.steps[at];
        let turn = Turn::alone(step, options.errand.clone());
        let def = carrier(&mut doc);
        let scopes = start(collection, options);
        let (filled, items) = session.substitute(step, turn, scopes, &def).await?;
        if !filled.failed.is_empty() {
            return Err(filled.failed.join("\n"));
        }
        put_back(&mut doc, filled.def);
        let mut missing = filled.missing;
        missing.extend(filled.unanswered);
        Ok(FilledDoc {
            doc,
            missing,
            items: Items(items),
        })
    }
}

/// A fake request carrying every string of `doc` as a header, so substitution needs no other data
/// types.
pub(crate) fn carrier(doc: &mut Value) -> RequestDef {
    let mut headers = vec![];
    each_text(doc, &mut |text| {
        headers.push(Param {
            key: "x".into(),
            value: Some(text.clone()),
            ..Param::default()
        });
    });
    RequestDef {
        method: "GET".into(),
        headers,
        auth: doc.get("auth").and_then(auth_of),
        ..RequestDef::default()
    }
}

/// Puts the substituted strings back, in the order they were taken.
pub(crate) fn put_back(doc: &mut Value, filled: RequestDef) {
    let mut texts = filled.headers.into_iter().filter_map(|header| header.value);
    each_text(doc, &mut |text| {
        if let Some(filled) = texts.next() {
            *text = filled;
        }
    });
    if let (Some(auth), Some(Value::Object(typed))) = (filled.auth, doc.get_mut("auth")) {
        typed.extend(auth.params);
    }
}

fn auth_of(value: &Value) -> Option<Auth> {
    let typed: &Map<String, Value> = value.as_object()?;
    let mut auth = Auth::new(typed.get("type")?.as_str()?);
    auth.params = typed.clone();
    auth.params.remove("type");
    Some(auth)
}

/// Visits every string except the top-level auth, which has its own path.
fn each_text(doc: &mut Value, visit: &mut impl FnMut(&mut String)) {
    fn walk(value: &mut Value, visit: &mut impl FnMut(&mut String)) {
        match value {
            Value::String(text) => visit(text),
            Value::Array(items) => items.iter_mut().for_each(|item| walk(item, visit)),
            Value::Object(map) => map.values_mut().for_each(|item| walk(item, visit)),
            _ => {}
        }
    }
    let typed_auth = doc.get("auth").and_then(auth_of).is_some();
    match doc {
        Value::Object(map) => map
            .iter_mut()
            .filter(|(key, _)| !typed_auth || *key != "auth")
            .for_each(|(_, value)| walk(value, visit)),
        other => walk(other, visit),
    }
}
