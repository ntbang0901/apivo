use s1post_model::parse_scope;
use s1post_store::environment_from_scope;
use serde_json::Value;

use super::unreadable;
use crate::{
    Beside, Bundle, Chosen, ENVIRONMENT_ID, Format, Source, Unreadable,
    text::{after_key, decode, top_keys},
    yaml,
};

/// Environments and globals: exports from the app, the Postman API wrapper, the bare array of old versions, and the
/// YAML files in a repo's `postman` folder.
pub struct PostmanScope;

impl Format for PostmanScope {
    fn id(&self) -> &'static str {
        "postman-environment"
    }

    fn name(&self) -> &'static str {
        "Postman"
    }

    fn recognizes(&self, source: &Source) -> bool {
        if yaml_scope(source.name).is_some() {
            return true;
        }
        let text = decode(source.bytes);
        if text.trim_start().starts_with('[') {
            return is_variables(text.trim_start()) && text.contains("\"value\"");
        }
        let keys = top_keys(&text);
        let has = |key: &str| keys.contains(&key);
        // These key names also appear in other apps' config files, so look at the variable list.
        let has_values = is_variables(after_key(&text, "values"));
        has("_postman_variable_scope")
            || has("values") && !has("item") && has_values
            || keys.len() == 1 && (has("environment") || has("globals")) && has_values
    }

    fn read(&self, source: &Source, _: &Chosen, _: &dyn Beside) -> Result<Bundle, Unreadable> {
        let mut bundle = Bundle::default();
        if let Some(is_globals) = yaml_scope(source.name) {
            let value: Value = yaml::parse(source.bytes)?;
            read_scope(&value, is_globals, &mut bundle)?;
            return Ok(bundle);
        }
        let value = super::json(source.bytes)?;
        let is_globals = value.is_array()
            || value.get("globals").is_some()
            || value.get("_postman_variable_scope").and_then(Value::as_str) == Some("globals");
        read_scope(&value, is_globals, &mut bundle)?;
        Ok(bundle)
    }
}

/// This text opens a list of variables. An empty list counts too.
fn is_variables(text: &str) -> bool {
    let Some(rest) = text.strip_prefix('[') else {
        return false;
    };
    let keys = top_keys(rest.split_inclusive('}').next().unwrap_or_default());
    rest.trim_start().starts_with(']') || keys.contains(&"key")
}

/// `Some(true)` is globals, `Some(false)` an environment, `None` not a Postman file.
fn yaml_scope(name: &str) -> Option<bool> {
    let stem = name
        .strip_suffix(".yaml")
        .or_else(|| name.strip_suffix(".yml"))?;
    if stem.ends_with(".globals") {
        Some(true)
    } else {
        stem.ends_with(".environment").then_some(false)
    }
}

pub(super) fn read_scope(
    value: &Value,
    is_globals: bool,
    bundle: &mut Bundle,
) -> Result<(), Unreadable> {
    let scope = parse_scope(value.to_string().as_bytes()).map_err(unreadable)?;
    let mut doc = environment_from_scope(&scope);
    if is_globals {
        bundle.globals.append(&mut doc.variables);
        return Ok(());
    }
    if let Some(id) = scope.id {
        doc.extra.insert(ENVIRONMENT_ID.into(), id.into());
    }
    bundle.environments.push(doc);
    Ok(())
}
