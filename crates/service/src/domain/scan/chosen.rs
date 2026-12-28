//! The values the user picked to move, and the names of the variables that will hold them.

use std::collections::HashSet;

use s1post_scan::{Scanner, rule};

use super::{
    ignore::{self, ScanSpotRef},
    replace,
    sources::Source,
    spots::{Spot, spots},
};
use crate::ApiError;

/// One value to move.
pub(super) struct Secret {
    pub value: String,
    /// Suggested variable name.
    pub hint: String,
    /// What this value is called in scan results.
    pub keys: Vec<String>,
}

fn hint(spot: &Spot) -> String {
    match spot.finding.rule {
        rule::PRIVATE_KEY => "private_key".into(),
        rule::JWT => "token".into(),
        rule::CONNECTION | rule::URL_PASSWORD => "password".into(),
        rule::KNOWN | rule::FIELD | rule::RANDOM | rule::CUSTOM => {
            let field = spot.field.to_lowercase();
            if field == "authorization" {
                return "token".into();
            }
            let name: String = field
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                .collect();
            let name = name.trim_matches('_');
            let name = if name.is_empty() { "secret" } else { name };
            name.to_owned()
        }
        provider => provider.replace('-', "_"),
    }
}

/// Values at the places the user picked, each value once.
pub(super) fn chosen(
    scanner: &Scanner,
    sources: &[Source],
    places: &[ScanSpotRef],
    (salt, workspace): (&str, &str),
) -> Result<Vec<Secret>, ApiError> {
    let mut secrets: Vec<Secret> = vec![];
    let mut read: Vec<(String, Spot)> = vec![];
    for place in places {
        if !read.iter().any(|(item, _)| item == &place.item) {
            let source = sources.iter().find(|source| source.id == place.item);
            if let Some(doc) = source.and_then(Source::shown) {
                let found = spots(scanner, doc)?;
                read.extend(found.into_iter().map(|spot| (place.item.clone(), spot)));
            }
        }
        let spot = ignore::at(&read, place)?;
        let key = spot.key(salt, workspace, &place.item);
        match secrets
            .iter_mut()
            .find(|secret| secret.value == spot.value())
        {
            Some(secret) => secret.keys.push(key),
            None => secrets.push(Secret {
                value: spot.value().to_owned(),
                hint: hint(spot),
                keys: vec![key],
            }),
        }
    }
    Ok(secrets)
}

/// Every existing variable name.
pub(super) fn names(sources: &[Source]) -> HashSet<String> {
    let docs = sources.iter().filter_map(Source::shown);
    let variables = docs.flat_map(replace::variables);
    variables.map(|variable| variable.name.clone()).collect()
}

/// A name no variable uses, so the new one neither shadows nor is shadowed.
pub(super) fn free_name(taken: &HashSet<String>, hint: &str) -> String {
    if !taken.contains(hint) {
        return hint.to_owned();
    }
    (2..)
        .map(|number| format!("{hint}_{number}"))
        .find(|name| !taken.contains(name))
        .unwrap_or_else(|| hint.to_owned())
}
