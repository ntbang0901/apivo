//! Reading app settings, and changing them after the user agrees.

use apivo_agent::policy::Deed;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::{
    permit::{AgentAction, AgentSettingChange, permit},
    run::{Reply, route},
    turn::Step,
};
use crate::ctx::Ctx;

/// Groups an agent neither reads nor changes: its own permissions, the vault, the secret scan, file
/// access outside the workspace and the file TLS keys are written to.
const CLOSED: [&str; 5] = ["agents", "vault", "scan", "files", "tlsKeyLog"];

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub(super) struct Settings {
    names: Vec<String>,
    set: Map<String, Value>,
}

/// Where the value is. `None` for a name no setting can have, such as one written with slashes to
/// slip past [`closed`].
fn pointer(name: &str) -> Option<String> {
    let is_plain = |part: &str| !part.is_empty() && part.chars().all(char::is_alphanumeric);
    name.split('.')
        .all(is_plain)
        .then(|| format!("/{}", name.replace('.', "/")))
}

fn closed(name: &str) -> bool {
    let group = name.split('.').next().unwrap_or_default();
    let lower = name.to_ascii_lowercase();
    CLOSED.contains(&group) || lower.contains("password") || lower.contains("secret")
}

/// `{"send.verifyTls": false}` and `{"send": {"verifyTls": false}}` mean the same.
fn leaves(prefix: &str, value: &Value, into: &mut Vec<(String, Value)>) {
    match value {
        Value::Object(fields) if !fields.is_empty() => {
            for (name, value) in fields {
                let name = match prefix {
                    "" => name.clone(),
                    prefix => format!("{prefix}.{name}"),
                };
                leaves(&name, value, into);
            }
        }
        other => into.push((prefix.to_owned(), other.clone())),
    }
}

/// `{"a.b": 1}` as `{"a": {"b": 1}}`.
pub(super) fn nested(name: &str, value: Value) -> Value {
    name.rsplit('.').fold(value, |inner, key| {
        Value::Object(Map::from_iter([(key.to_owned(), inner)]))
    })
}

pub(super) async fn settings(ctx: &Ctx, given: Settings) -> Result<Reply, String> {
    let now = route(ctx, "settings.get", json!({})).await?;
    let read = |name: &str| now.pointer(&pointer(name)?).cloned();
    if given.set.is_empty() {
        if given.names.is_empty() {
            let mut all = now.clone();
            if let Some(fields) = all.as_object_mut() {
                fields.retain(|name, _| !closed(name));
            }
            return Ok(Reply::Data(all));
        }
        let mut told = Map::new();
        for name in given.names {
            if closed(&name) {
                return Err(format!("agents may not read {name}"));
            }
            let value = read(&name).ok_or_else(|| format!("there is no setting {name}"))?;
            told.insert(name, value);
        }
        return Ok(Reply::Data(Value::Object(told)));
    }
    let mut wanted = vec![];
    leaves("", &Value::Object(given.set), &mut wanted);
    let mut changes = vec![];
    for (name, value) in &wanted {
        if closed(name) {
            return Err(format!("agents may not change {name}"));
        }
        let before = read(name).ok_or_else(|| format!("there is no setting {name}"))?;
        changes.push(AgentSettingChange {
            name: name.clone(),
            before: before.to_string(),
            after: value.to_string(),
        });
    }
    permit(ctx, Deed::Setting, "setting", || AgentAction::Settings {
        changes,
    })
    .await?;
    let mut set = vec![];
    for (name, value) in wanted {
        let detail = json!({ "name": name, "before": read(&name), "after": value });
        let step = Step::begin(ctx, "setting", "", &name, &detail).map_err(|e| e.message)?;
        let change = json!({ "change": nested(&name, value) });
        match route(ctx, "settings.change", change).await {
            Ok(_) => step.done(ctx, "", &detail).map_err(|e| e.message)?,
            Err(error) => {
                step.drop(ctx);
                return Err(format!("{name}: {error}"));
            }
        }
        set.push(name);
    }
    Ok(Reply::Data(json!({ "changed": set })))
}
