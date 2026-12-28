use s1post_core::Auth;
use s1post_model::{Extra, Param};
use serde_json::Value;

use crate::{AuthDoc, Field};

const NO_AUTH: &str = "noauth";
const NONE: &str = "none";

pub(super) fn describe(text: &str) -> Option<Value> {
    (!text.is_empty()).then(|| text.into())
}

/// A description in the collection file is text, or `{"content": …, "type": "text/markdown"}`.
pub(super) fn description(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Object(map)) => map
            .get("content")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        _ => String::new(),
    }
}

pub(super) fn auth_to_model(doc: &AuthDoc) -> Auth {
    Auth {
        kind: match doc.kind.as_str() {
            NONE => NO_AUTH.into(),
            kind => kind.into(),
        },
        params: doc.params.clone(),
    }
}

pub(super) fn auth_from_model(auth: &Auth) -> AuthDoc {
    AuthDoc {
        kind: match auth.kind.as_str() {
            NO_AUTH => NONE.into(),
            kind => kind.into(),
        },
        params: auth.params.clone(),
    }
}

pub(super) fn param(field: &Field) -> Param {
    let mut extra = Extra::new();
    if let Some(text) = describe(&field.description) {
        extra.insert("description".into(), text);
    }
    Param {
        key: field.name.clone(),
        value: field.value.clone(),
        disabled: !field.enabled,
        extra,
    }
}

pub(super) fn field(param: &Param) -> Field {
    Field {
        name: param.key.clone(),
        value: param.value.clone(),
        description: description(param.extra.get("description")),
        enabled: !param.disabled,
    }
}

/// The parent's headers come first. When a child sets a header of the same name, the parent's is
/// dropped, even if the child's row is disabled: that is how a user turns an inherited header off.
pub(super) fn own_headers_over(inherited: &[Field], own: &[Field]) -> Vec<Field> {
    let replaced = |name: &str| {
        own.iter()
            .any(|field| field.name.trim().eq_ignore_ascii_case(name.trim()))
    };
    inherited
        .iter()
        .filter(|field| field.enabled && !replaced(&field.name))
        .chain(own)
        .cloned()
        .collect()
}
