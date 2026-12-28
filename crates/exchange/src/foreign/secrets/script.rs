//! Tokens and passwords written directly in scripts. A string carrying a secret becomes a variable read, because
//! a `{{name}}` inside a JavaScript string is not replaced when the script runs.

use std::ops::Range;

use super::{
    SCHEMES, secret_header, variable_name,
    vault::{Vault, worth_hiding},
};
use crate::{
    looks_secret,
    script::{Kind, Token, tokens},
};

pub(super) fn hide(source: &mut String, vault: &mut Vault) {
    if source.is_empty() {
        return;
    }
    let found = tokens(source);
    let mut changes: Vec<(Range<usize>, String)> = vec![];
    let mut covered = 0;
    for (index, token) in found.iter().enumerate() {
        // Between two fragments there are only comments and whitespace.
        comment(source, covered..token.at.start, vault, &mut changes);
        covered = token.at.end;
        if token.kind != Kind::Literal {
            continue;
        }
        let code = Code {
            source,
            tokens: &found,
        };
        let text = code.text(index);
        let new = match text.chars().next() {
            Some('\'' | '"') => code.string(index, vault),
            Some('`' | '}') => template(text, vault),
            _ => None,
        };
        if let Some(new) = new {
            changes.push((token.at.clone(), new));
        }
    }
    comment(source, covered..source.len(), vault, &mut changes);
    for (at, new) in changes.into_iter().rev() {
        source.replace_range(at, &new);
    }
}

fn comment(
    source: &str,
    at: Range<usize>,
    vault: &Vault,
    changes: &mut Vec<(Range<usize>, String)>,
) {
    let old = &source[at.clone()];
    let mut new = old.to_owned();
    vault.scrub(&mut new);
    if new != old {
        changes.push((at, new));
    }
}

fn read(name: &str) -> String {
    format!("pm.collectionVariables.get('{name}')")
}

fn template(text: &str, vault: &Vault) -> Option<String> {
    let mut new = text.to_owned();
    for (value, name) in vault.distinct() {
        if new.contains(value) {
            new = new.replace(value, &format!("${{{}}}", read(name)));
        }
    }
    (new != text).then_some(new)
}

struct Code<'a> {
    source: &'a str,
    tokens: &'a [Token],
}

impl<'a> Code<'a> {
    fn text(&self, index: usize) -> &'a str {
        self.tokens
            .get(index)
            .map_or("", |token| &self.source[token.at.clone()])
    }

    fn back(&self, index: usize, by: usize) -> &'a str {
        index.checked_sub(by).map_or("", |at| self.text(at))
    }

    /// Replacement for the string at `index`, `None` when it carries nothing.
    fn string(&self, index: usize, vault: &mut Vault) -> Option<String> {
        let value = unquote(self.text(index))?;
        // Turning an object key into a call would break the script's syntax.
        if self.text(index + 1) == ":" && matches!(self.back(index, 1), "{" | ",") {
            return None;
        }
        let scheme = value.split_once(' ').filter(|(scheme, secret)| {
            SCHEMES.contains(scheme)
                && secret.len() >= 8
                && !secret.contains([' ', '{'])
                && secret.chars().any(|c| !c.is_ascii_alphabetic())
        });
        if let Some((scheme, secret)) = scheme {
            let name = vault.name_for(secret, "token")?;
            return Some(format!("('{scheme} ' + {})", read(&name)));
        }
        if is_jwt(&value) {
            return vault.name_for(&value, "token").map(|name| read(&name));
        }
        if let Some(wanted) = self.label(index).and_then(wanted_name)
            && worth_hiding(&wanted, &value)
            && !value.contains(char::is_whitespace)
            && !value.contains("://")
        {
            return vault.name_for(&value, &wanted).map(|name| read(&name));
        }
        inside(&value, vault)
    }

    /// The name next to a string: `name = "…"`, `name: "…"`, `set('name', "…")`, `{ key: 'name', value: "…" }`.
    fn label(&self, index: usize) -> Option<String> {
        let name_at = |at: usize| {
            let text = self.text(at);
            match self.tokens.get(at)?.kind {
                Kind::Name => Some(text.to_owned()),
                Kind::Literal => unquote(text),
                Kind::Punct => None,
            }
        };
        let mut before = index.checked_sub(1)?;
        match self.text(before) {
            "," => (self.back(before, 2) == "(")
                .then(|| name_at(before.checked_sub(1)?))
                .flatten(),
            ":" | "=" | "==" | "===" | "!=" | "!==" => {
                before = before.checked_sub(1)?;
                if self.text(before) == "]" {
                    return name_at(before.checked_sub(1)?);
                }
                let name = name_at(before)?;
                let is_pair = name == "value"
                    && self.back(before, 1) == ","
                    && self.back(before, 3) == ":"
                    && self.back(before, 4).trim_matches(['\'', '"']) == "key";
                match is_pair {
                    true => name_at(before.checked_sub(2)?),
                    false => Some(name),
                }
            }
            _ => None,
        }
    }
}

/// Variable name for the value next to `label`, `None` when the name does not sound secret.
fn wanted_name(label: String) -> Option<String> {
    if let Some(name) = secret_header(&label) {
        return Some(name.to_owned());
    }
    looks_secret(&label, "").then(|| variable_name(&label))
}

/// A longer string copying a known secret verbatim is rebuilt from the variable.
fn inside(value: &str, vault: &Vault) -> Option<String> {
    let (secret, name) = vault
        .distinct()
        .find(|(secret, _)| value.contains(secret))?;
    let (before, after) = value.split_once(secret)?;
    let mut parts = vec![];
    if !before.is_empty() {
        parts.push(serde_json::Value::from(before).to_string());
    }
    parts.push(read(name));
    if !after.is_empty() {
        let rest =
            inside(after, vault).unwrap_or_else(|| serde_json::Value::from(after).to_string());
        parts.push(rest);
    }
    Some(match &parts[..] {
        [only] => only.clone(),
        many => format!("({})", many.join(" + ")),
    })
}

fn is_jwt(value: &str) -> bool {
    let parts: Vec<&str> = value.split('.').collect();
    parts.len() == 3
        && parts[0].starts_with("eyJ")
        && parts.iter().all(|part| {
            part.chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_".contains(c))
        })
}

/// The value of a JavaScript string. `None` when it has an unreadable escape.
fn unquote(text: &str) -> Option<String> {
    let quote = text.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
    let inner = text.strip_prefix(quote)?.strip_suffix(quote)?;
    let mut out = String::with_capacity(inner.len());
    let mut letters = inner.chars();
    while let Some(letter) = letters.next() {
        if letter != '\\' {
            out.push(letter);
            continue;
        }
        match letters.next()? {
            'n' => out.push('\n'),
            't' => out.push('\t'),
            'r' => out.push('\r'),
            'u' => {
                let hex: String = letters.by_ref().take(4).collect();
                out.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?);
            }
            'x' | '0' | 'b' | 'f' | 'v' => return None,
            other => out.push(other),
        }
    }
    Some(out)
}
