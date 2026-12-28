mod json;
mod parse;
mod wire;

pub use wire::Encoding;

use s1post_core::{Variable, value_to_text};

use crate::{
    Extra, Lookup, Param, substitute,
    substitute::{outside_tokens, split_once_outside},
};

/// A URL as the user writes it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UrlDef {
    pub protocol: Option<String>,
    /// The name and password before `@`, verbatim.
    pub auth: Option<String>,
    pub host: Option<String>,
    pub port: Option<String>,
    /// `None` when the URL has no path; each element is a segment between two `/`.
    pub path: Option<Vec<String>>,
    pub query: Vec<Param>,
    pub hash: Option<String>,
    /// Values for the `:name` segments of the path.
    pub variables: Vec<Variable>,
    pub extra: Extra,
}

/// The message does not repeat the host or port: when a password has an unencoded `/`, a piece of the
/// password lands there.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum UrlError {
    #[error("the URL is empty")]
    Empty,
    #[error("invalid URL: {0}")]
    Invalid(String),
    #[error("unsupported protocol: {0}")]
    Scheme(String),
}

impl UrlDef {
    /// Joins back into a string: disabled query rows dropped, `:name` not yet replaced, nothing encoded.
    pub fn text(&self) -> String {
        self.compose(self.auth.as_deref(), self.path.as_deref())
    }

    fn compose(&self, auth: Option<&str>, path: Option<&[String]>) -> String {
        let mut text = String::new();
        if let Some(protocol) = self.protocol.as_deref().filter(|name| !name.is_empty()) {
            // Some files write `://` inside `protocol`.
            let name = ["://", ":/", ":"]
                .iter()
                .find_map(|end| protocol.strip_suffix(end));
            text.push_str(name.unwrap_or(protocol));
            text.push_str("://");
        }
        if let Some(auth) = auth {
            text.push_str(auth);
            text.push('@');
        }
        text.push_str(self.host.as_deref().unwrap_or(""));
        if let Some(port) = &self.port {
            text.push(':');
            text.push_str(port);
        }
        if let Some(path) = path {
            text.push('/');
            text.push_str(&path.join("/"));
        }
        if let Some(query) = self.query_text() {
            text.push('?');
            text.push_str(&query);
        }
        if let Some(hash) = &self.hash {
            text.push('#');
            text.push_str(hash);
        }
        text
    }

    /// `None` when no query row is enabled.
    fn query_text(&self) -> Option<String> {
        let mut text: Option<String> = None;
        for param in self.query.iter().filter(|param| !param.disabled) {
            let text = match &mut text {
                Some(text) => {
                    text.push('&');
                    text
                }
                None => text.insert(String::new()),
            };
            text.push_str(&escape_outside(&param.key, &['&', '#', '=']));
            if let Some(value) = &param.value {
                text.push('=');
                text.push_str(&escape_outside(value, &['&', '#']));
            }
        }
        text
    }

    /// The path segments, with `:name` replaced by the values in `variables`.
    ///
    /// A name runs to the first dot, so `:id.json` uses the variable `id`. With an empty value `:name`
    /// stays as it is, and the disabled flag of a variable is ignored.
    fn filled_path(&self) -> Option<Vec<String>> {
        let fill = |segment: &String| {
            let Some(name) = path_variable(segment) else {
                return segment.clone();
            };
            let variable = self.variables.iter().rfind(|variable| variable.key == name);
            match variable.map(|variable| value_to_text(&variable.value)) {
                Some(value) if !value.is_empty() => value + &segment[1 + name.len()..],
                _ => segment.clone(),
            }
        };
        Some(self.path.as_ref()?.iter().map(fill).collect())
    }

    /// Substitutes over the whole string before splitting again, because a variable may hold a whole piece
    /// of the URL, such as `{{base}}` being `https://h.com/v1` or `{{params}}` being `a=1&b=2`.
    ///
    /// The name and password are substituted separately: a password with `/`, `?` or `#` joined into the
    /// string would turn the rest of it into the host name.
    pub(crate) fn resolve(&self, lookup: &dyn Lookup, missing: &mut Vec<String>) -> UrlDef {
        let text = self.compose(None, self.filled_path().as_deref());
        let mut url = UrlDef::parse(&substitute(&text, lookup, missing));
        if let Some(auth) = &self.auth {
            url.auth = Some(match split_once_outside(auth, ':') {
                Some((user, password)) => {
                    let user = substitute(user, lookup, missing).replace(':', "%3A");
                    format!("{user}:{}", substitute(password, lookup, missing))
                }
                None => substitute(auth, lookup, missing),
            });
        }
        url.extra = self.extra.clone();
        url
    }
}

/// The variable name of a `:name` path segment, or `None` when the segment is plain text.
fn path_variable(segment: &str) -> Option<&str> {
    let name = segment.strip_prefix(':')?.split('.').next()?;
    (!name.is_empty()).then_some(name)
}

/// Encodes `special` so that separators inside a value are not read as separators.
/// Text inside `{{…}}` is left alone, because it is a variable name.
fn escape_outside(text: &str, special: &[char]) -> String {
    let mut out = String::new();
    let mut copied = 0;
    for (at, c) in outside_tokens(text).filter(|(_, c)| special.contains(c)) {
        out.push_str(&text[copied..at]);
        out.push_str(&format!("%{:02X}", c as u32));
        copied = at + 1;
    }
    out + &text[copied..]
}
