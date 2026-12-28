//! How a token is obtained is stored with the token, outside the vault. So it holds item names, not values.

use std::{
    borrow::Cow,
    cmp::Reverse,
    collections::{BTreeSet, HashMap},
};

use s1post_model::{substitute, variable_names};
use s1post_oauth::Config;
use serde_json::Value;

use super::{Known, Released, VAULT_PREFIX, Vault};
use crate::tokens::{Desk, TokenError, TokenInfo, TokenOrigin};

/// Anything shorter may match any piece of text, so it is only replaced when it is the whole field.
const SHORTEST_PART: usize = 4;

impl Released {
    /// A transformed value cannot be written back as an item name, so drop the way of getting the token.
    pub fn strip(&self, info: TokenInfo) -> TokenInfo {
        let known = self.lock();
        if known.secrets.is_empty() {
            return info;
        }
        let shown = |text: &str| known.all.known(text).into_owned();
        TokenInfo {
            name: shown(&info.name),
            origin: match info.origin {
                TokenOrigin::OAuth { grant, host, scope } => TokenOrigin::OAuth {
                    grant,
                    host: shown(&host),
                    scope: scope.as_deref().map(shown),
                },
                other => other,
            },
            config: info.config.and_then(|config| known.shelved(&config)),
            ..info
        }
    }
}

impl Known {
    fn shelved(&self, config: &Config) -> Option<Box<Config>> {
        let mut config = serde_json::to_value(config).ok()?;
        let mut is_clean = true;
        each_text(&mut config, &mut |text| {
            *text = self.named(text);
            is_clean &= matches!(self.all.known(text), Cow::Borrowed(_));
        });
        let config = is_clean.then(|| serde_json::from_value(config).ok())?;
        config.map(Box::new)
    }

    /// The item name in place of its value.
    fn named(&self, text: &str) -> String {
        let mut text = text.to_owned();
        let values = self.secrets.iter().map(|(secret, _)| {
            // The token settings already trimmed surrounding whitespace.
            let value = secret.value.trim();
            (value, format!("{{{{{VAULT_PREFIX}{}}}}}", secret.name))
        });
        let mut values: Vec<_> = values.filter(|(value, _)| !value.is_empty()).collect();
        // A short value may be part of a longer one.
        values.sort_by_key(|(value, _)| Reverse(value.len()));
        for (value, name) in values {
            if text == value {
                return name;
            }
            if value.chars().count() >= SHORTEST_PART {
                text = text.replace(value, &name);
            }
        }
        text
    }
}

impl Desk {
    /// Token settings just read from the store, with vault values back in place of item names.
    pub async fn refill(
        &mut self,
        config: Config,
        vault: &dyn Vault,
    ) -> Result<Config, TokenError> {
        let mut filled = serde_json::to_value(&config).map_err(TokenError::failed)?;
        let mut names = BTreeSet::new();
        each_text(&mut filled, &mut |text| {
            let items = variable_names(text).filter(|name| name.starts_with(VAULT_PREFIX));
            names.extend(items.map(str::to_owned));
        });
        if names.is_empty() {
            return Ok(config);
        }
        let mut values = HashMap::new();
        for name in names {
            let item = &name[VAULT_PREFIX.len()..];
            let secret = vault.secret(item).await.map_err(TokenError::failed)?;
            let secret = secret.ok_or_else(|| {
                TokenError::failed(format!("the vault has no usable item for: {name}"))
            })?;
            self.hold(&secret);
            values.insert(name, secret.value);
        }
        let lookup = |name: &str| values.get(name).cloned();
        each_text(&mut filled, &mut |text| {
            *text = substitute(text, &lookup, &mut vec![]);
        });
        // As when reading from a request: only passwords keep surrounding whitespace.
        for (name, field) in filled.as_object_mut().into_iter().flatten() {
            if name != "password"
                && let Value::String(text) = field
            {
                *text = text.trim().to_owned();
            }
        }
        serde_json::from_value(filled).map_err(TokenError::failed)
    }
}

fn each_text(value: &mut Value, change: &mut dyn FnMut(&mut String)) {
    match value {
        Value::String(text) => change(text),
        Value::Array(items) => items.iter_mut().for_each(|item| each_text(item, change)),
        Value::Object(fields) => fields.values_mut().for_each(|item| each_text(item, change)),
        _ => {}
    }
}
