use s1post_core::plural;

use super::scan::{Dialect, Token, TokenKind, scan};
use crate::{Cell, Trouble, kinds::number};

/// The statement with every placeholder turned into `?1`, `?2`…
#[derive(Clone, Debug)]
pub struct Bound {
    pub sql: String,
    pub params: Vec<Cell>,
    /// Each piece: (new start, new length, old start, old length), in bytes.
    pieces: Vec<(usize, usize, usize, usize)>,
    /// Secret values present in the statement or its parameters.
    pub(crate) secrets: Vec<String>,
}

impl Bound {
    /// The result of a statement carrying secret values is not written to disk.
    pub fn has_secret(&self) -> bool {
        !self.secrets.is_empty()
    }

    /// SQLite copies a wrong column or parameter name into its error, and that spot may hold a secret.
    pub(crate) fn hide(&self, message: String) -> String {
        (self.secrets.iter()).fold(message, |text, secret| text.replace(secret, "****"))
    }

    /// Character position in the typed statement, from a byte position in the rewritten one.
    pub fn original(&self, at: usize, typed: &str) -> usize {
        let byte = self
            .pieces
            .iter()
            .find(|(new, length, ..)| at < new + length)
            .map_or(typed.len(), |&(new, length, old, old_length)| {
                if length == old_length {
                    old + at.saturating_sub(new)
                } else {
                    old
                }
            });
        typed.get(..byte).map_or(0, |head| head.chars().count())
    }
}

/// The value of a variable by name.
type Variable<'a> = dyn Fn(&str) -> Option<String> + 'a;

/// Number of `?` or `$1` parameters the statement needs.
pub fn placeholders(sql: &str, dialect: Dialect) -> Result<usize, Trouble> {
    let mut plain = 0;
    let mut numbered = 0;
    for token in scan(sql, dialect) {
        if token.kind != TokenKind::Placeholder {
            continue;
        }
        match sql[token.start + 1..token.end].parse::<usize>() {
            Ok(number @ 1..=999) => numbered = numbered.max(number),
            Ok(_) => return Err(Trouble::sql("parameter numbers go from 1 to 999")),
            Err(_) => plain += 1,
        }
    }
    if plain > 0 && numbered > 0 {
        return Err(Trouble::sql(
            "a query can use only one parameter style: `?` or `$1`",
        ));
    }
    Ok(plain.max(numbered))
}

/// `{{x}}` outside quotes becomes a parameter, so a value with a quote or `; DROP` is still only a value. Inside
/// quotes it is written into the text with quotes escaped. `values` are the parameters the user gave.
pub fn bind(
    sql: &str,
    values: &[Cell],
    variable: &Variable<'_>,
    dialect: Dialect,
) -> Result<Bound, Trouble> {
    filled(sql, values, Some(variable), dialect)
}

/// Like [`bind`] for a statement written in a script: `{{x}}` is not replaced, since scripts pass their own variables through `?`.
pub fn bind_as_written(sql: &str, values: &[Cell], dialect: Dialect) -> Result<Bound, Trouble> {
    filled(sql, values, None, dialect)
}

fn filled(
    sql: &str,
    values: &[Cell],
    variable: Option<&Variable<'_>>,
    dialect: Dialect,
) -> Result<Bound, Trouble> {
    let wanted = placeholders(sql, dialect)?;
    if wanted != values.len() {
        let given = values.len();
        let needed = plural(wanted, "parameter");
        return Err(Trouble::sql(if given < wanted {
            format!("this query needs {needed} but got only {given}")
        } else {
            format!("this query needs {needed} but got {given}")
        }));
    }
    let given = values.iter().any(|cell| match cell {
        Cell::Text(text) => points_to_vault(text),
        _ => false,
    });
    if variable.is_some() && given {
        return Err(from_vault());
    }
    let resolve = |name: &str| {
        let name = name.trim();
        let Some(variable) = variable else {
            return Err(Trouble::sql(format!(
                "SQL in a script does not replace variables; pass the value of {name} through a ? \
                 parameter"
            )));
        };
        if name.starts_with(VAULT) {
            return Err(from_vault());
        }
        let value = variable(name);
        let value = value.ok_or_else(|| Trouble::sql(format!("no variable named {name}")))?;
        // A secret variable may only point at a vault entry, and the entry name is not the value.
        if points_to_vault(&value) {
            return Err(from_vault());
        }
        Ok(value)
    };
    let mut bound = Bound {
        sql: String::new(),
        params: values.to_vec(),
        pieces: vec![],
        secrets: vec![],
    };
    let mut seen = 0;
    for token in scan(sql, dialect) {
        let text = &sql[token.start..token.end];
        let new = match token.kind {
            TokenKind::Placeholder => match text[1..].parse::<usize>() {
                Ok(number) => format!("?{number}"),
                Err(_) => {
                    seen += 1;
                    format!("?{seen}")
                }
            },
            TokenKind::Variable => {
                let value = resolve(&text[2..text.len() - 2])?;
                let cell = number(&value).unwrap_or(Cell::Text(value));
                bound.params.push(cell);
                format!("?{}", bound.params.len())
            }
            TokenKind::Text | TokenKind::Name if variable.is_some() && text.contains("{{") => {
                inside(token, text, &resolve)?
            }
            _ => text.to_owned(),
        };
        bound
            .pieces
            .push((bound.sql.len(), new.len(), token.start, text.len()));
        bound.sql.push_str(&new);
    }
    Ok(bound)
}

const VAULT: &str = "vault:";

fn points_to_vault(value: &str) -> bool {
    value.contains(&format!("{{{{{VAULT}"))
}

/// A vault secret is only sent to the hosts it allows, while the result of an SQL query can
/// go anywhere.
fn from_vault() -> Trouble {
    Trouble::sql(
        "SQL cannot read from the vault. Put the value in a secret variable of the environment, then use \
        the variable name",
    )
}

fn inside(
    token: Token,
    text: &str,
    resolve: &dyn Fn(&str) -> Result<String, Trouble>,
) -> Result<String, Trouble> {
    let close = match text.chars().next() {
        Some('[') => ']',
        Some(open) => open,
        None => return Ok(String::new()),
    };
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        let Some(length) = rest[start..].find("}}") else {
            break;
        };
        let value = resolve(&rest[start + 2..start + length])?;
        out.push_str(&rest[..start]);
        if close == '$' {
            // A `$tag$` string has no escaping, so a value containing `$` could close the string early.
            if value.contains('$') {
                return Err(Trouble::sql(
                    "the variable value contains $ and cannot be placed inside a $$ string",
                ));
            }
            out.push_str(&value);
        } else {
            out.push_str(&value.replace(close, &format!("{close}{close}")));
        }
        rest = &rest[start + length + 2..];
    }
    out.push_str(rest);
    debug_assert!(matches!(token.kind, TokenKind::Text | TokenKind::Name));
    Ok(out)
}
