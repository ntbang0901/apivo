mod escape;
mod filled;
mod inside;

use std::{
    cell::{Cell, RefCell},
    collections::{BTreeSet, HashMap},
};

pub(crate) use s1post_core::value_in_request as text;
use s1post_core::{Scopes, Variable};
use s1post_dynamic::expression::{Expression, Outcome, ResponseRef};
use s1post_model::{Lookup, RequestDef};

pub(crate) use filled::Filled;
use filled::Found;
use inside::{Inside, label};

use crate::{
    files::FileAccess,
    vault::{Taken, VAULT_PREFIX},
};

/// Operating system environment variables are written `{{env:NAME}}`.
const ENV_PREFIX: &str = "env:";

/// Looks up variables for one request: vault, collection scopes, then `env:`, dynamic variables and expressions.
pub(crate) struct Variables<'a> {
    pub scopes: &'a Scopes,
    pub environment: &'a HashMap<String, String>,
    pub files: &'a FileAccess,
    pub answers: &'a HashMap<String, String>,
    /// Responses already fetched, or why not.
    pub responses: &'a HashMap<ResponseRef, Result<String, String>>,
    /// Items asked of the vault. `None` when the run has no vault.
    pub vault: Option<&'a Taken>,
    /// Dataset, source and view names, looked up after every variable.
    pub names: &'a HashMap<String, String>,
    /// Use the default of questions nobody answered.
    pub defaults: bool,
    pub found: RefCell<Found>,
    pub depth: Cell<usize>,
    /// Whether the expression being evaluated touched a value that must be hidden.
    pub touched: Cell<Touched>,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Touched {
    secret: bool,
    vault: bool,
}

impl Touched {
    const SECRET: Self = Self {
        secret: true,
        vault: false,
    };
    const VAULT: Self = Self {
        secret: true,
        vault: true,
    };

    fn or(self, other: Self) -> Self {
        Self {
            secret: self.secret || other.secret,
            vault: self.vault || other.vault,
        }
    }
}

impl Variables<'_> {
    fn touch(&self, what: Touched) {
        self.touched.set(self.touched.get().or(what));
    }

    fn scoped(&self, name: &str) -> Option<String> {
        let found = self.scopes.find(name)?;
        if found.kind.as_deref() == Some("secret") {
            self.touch(Touched::SECRET);
        }
        Some(text(&found.value))
    }

    /// `token` is the whole text between the braces that mentions `name`.
    fn plain(&self, token: &str, name: &str) -> Option<String> {
        if let (Some(taken), Some(item)) = (self.vault, name.strip_prefix(VAULT_PREFIX)) {
            let mut found = self.found.borrow_mut();
            match taken.get(item) {
                // A vault item beats a collection variable of the same name, so ask the vault first.
                None => {
                    found.items.push((token.to_owned(), item.to_owned()));
                    return None;
                }
                Some(Some(secret)) => {
                    found.given.insert(item.to_owned());
                    self.touch(Touched::VAULT);
                    // Secrets are literal: a password containing `{{` must arrive exactly as typed.
                    let value = escape::escape(&secret.value);
                    found.escaped |= value.len() > secret.value.len();
                    return Some(value);
                }
                Some(None) => {}
            }
        }
        if let Some(value) = self.scoped(name) {
            return Some(value);
        }
        if let Some(name) = name.strip_prefix(ENV_PREFIX) {
            return self.environment.get(name).cloned();
        }
        if name.starts_with('$') {
            return s1post_dynamic::generate(name);
        }
        self.names.get(name).cloned()
    }

    fn compute(&self, token: &str, expression: &Expression) -> Option<String> {
        let is_inner = self.depth.get() > 0;
        let before = self.touched.take();
        let outcome = expression.evaluate(&Inside {
            variables: self,
            token,
        });
        let own = self.touched.get();
        self.touch(before);
        match outcome {
            Outcome::Value(value) => {
                let mut found = self.found.borrow_mut();
                if own.vault {
                    found.unsealed.push(value.clone());
                } else if !is_inner {
                    found.derived.push(Variable {
                        kind: own.secret.then(|| "secret".to_owned()),
                        ..Variable::new(label(&expression.source), value.as_str())
                    });
                }
                let escaped = escape::escape(&value);
                found.escaped |= escaped.len() > value.len();
                Some(escaped)
            }
            Outcome::Missing => None,
            Outcome::Failed(reason) => {
                let mut found = self.found.borrow_mut();
                found.failed.entry(token.to_owned()).or_insert(reason);
                None
            }
        }
    }

    /// Vault items that `part` (not substituted) uses, through other variables and functions too.
    pub fn items_in(&self, part: &RequestDef) -> BTreeSet<String> {
        self.found.borrow_mut().given.clear();
        part.resolve(self, &mut vec![]);
        std::mem::take(&mut self.found.borrow_mut().given)
    }
}

impl Lookup for Variables<'_> {
    fn get(&self, name: &str) -> Option<String> {
        if let Some(value) = self.plain(name, name) {
            return Some(value);
        }
        match Expression::parse(name)? {
            Ok(expression) => self.compute(name, &expression),
            Err(reason) => {
                let mut found = self.found.borrow_mut();
                found.failed.entry(name.to_owned()).or_insert(reason);
                None
            }
        }
    }
}
