use s1post_core::Variable;
use serde_json::Value;

use super::{UrlDef, path_variable};
use crate::{
    param::parse_query,
    substitute::{outside_tokens, split_once_outside, split_outside},
    text::is_space,
};

impl UrlDef {
    /// Splits a URL string, accepting `{{variables}}` anywhere.
    pub fn parse(text: &str) -> Self {
        let mut url = Self::default();
        let text = text.trim_start_matches(is_space);
        let (text, hash) = cut(text, '#');
        let (text, query) = cut(text, '?');
        url.hash = hash.map(str::to_owned);
        url.query = query.map(parse_query).unwrap_or_default();

        let text = forward_slashes(text);
        let mut rest = text.as_str();
        let colon =
            outside_tokens(rest).find(|(at, c)| *c == ':' && rest[*at..].starts_with("://"));
        if let Some((at, _)) = colon {
            let protocol = &rest[..at];
            rest = &rest[at + 3..];
            if !protocol.eq_ignore_ascii_case("file") {
                rest = rest.trim_start_matches('/');
            }
            url.protocol = Some(protocol.to_owned());
        }

        let (authority, path) = cut(rest, '/');
        url.path = path.map(split_path);
        url.variables = path_variables(url.path.as_deref().unwrap_or_default());

        let last = |text: &str, wanted: char| {
            outside_tokens(text)
                .rfind(|(_, c)| *c == wanted)
                .map(|(at, _)| at)
        };
        let mut host = authority;
        if let Some(at) = last(host, '@') {
            url.auth = Some(host[..at].to_owned());
            host = &host[at + 1..];
        }
        // A `:` inside square brackets belongs to an IPv6 address.
        if let Some(at) = last(host, ':').filter(|at| !host[*at..].contains(']')) {
            url.port = Some(host[at + 1..].to_owned());
            host = &host[..at];
        }
        url.host = Some(host.to_owned()).filter(|host| !host.is_empty());
        url
    }
}

fn cut(text: &str, separator: char) -> (&str, Option<&str>) {
    match split_once_outside(text, separator) {
        Some((before, after)) => (before, Some(after)),
        None => (text, None),
    }
}

pub(super) fn split_path(path: &str) -> Vec<String> {
    split_outside(path, '/')
        .into_iter()
        .map(str::to_owned)
        .collect()
}

fn forward_slashes(text: &str) -> String {
    split_outside(text, '\\').join("/")
}

/// Every `:name` in the path gets a row with no value, for the user and scripts to fill in.
pub(super) fn path_variables(path: &[String]) -> Vec<Variable> {
    let mut variables: Vec<Variable> = vec![];
    for name in path.iter().filter_map(|segment| path_variable(segment)) {
        if !variables.iter().any(|variable| variable.key == name) {
            variables.push(Variable {
                kind: Some("any".into()),
                ..Variable::new(name, Value::Null)
            });
        }
    }
    variables
}
