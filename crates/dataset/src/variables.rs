//! Values of `{{name}}` in the SQL and parameters of a dataset. Shared by the app and the command line.

use std::{cell::RefCell, collections::HashMap};

use s1post_core::{Scopes, value_in_request};
use s1post_model::substitute;

use crate::{
    Cell, Trouble, cell_of_text,
    sql::{self, Bound, Dialect},
};

/// The variables a statement can use: those in `scopes`, `{{env:NAME}}`, then dynamic variables.
pub struct Known<'a> {
    scopes: &'a Scopes,
    named: Option<&'a HashMap<String, String>>,
    /// Values of `{{env:NAME}}` that were handed out. They are usually passwords.
    given: RefCell<Vec<String>>,
}

impl<'a> Known<'a> {
    pub fn new(scopes: &'a Scopes) -> Self {
        Self {
            scopes,
            named: None,
            given: RefCell::default(),
        }
    }

    /// `named` is what the person running allows `{{env:NAME}}` to read. A view may be written by someone else, so
    /// the machine's environment variables are never taken automatically.
    pub fn with_named(scopes: &'a Scopes, named: &'a HashMap<String, String>) -> Self {
        Self {
            named: Some(named),
            ..Self::new(scopes)
        }
    }

    fn lookup(&self, name: &str) -> Option<String> {
        if let Some(found) = self.scopes.find(name) {
            return Some(value_in_request(&found.value));
        }
        if let Some(name) = name.strip_prefix("env:") {
            let found = self.named?.get(name).cloned();
            self.given.borrow_mut().extend(found.clone());
            return found;
        }
        if name.starts_with('$') {
            return s1post_dynamic::generate(name);
        }
        None
    }

    fn fill(&self, text: &str) -> String {
        substitute(text, &|name: &str| self.lookup(name), &mut vec![])
    }

    /// A parameter the user typed: variables are replaced, then a numeric-looking one is a number.
    pub fn param(&self, text: &str) -> Cell {
        cell_of_text(&self.fill(text))
    }

    /// Put values into the statement and remember the secret values it carries.
    pub fn bind(&self, typed: &str, params: &[Cell]) -> Result<Bound, Trouble> {
        let value = |name: &str| Some(self.fill(&self.lookup(name)?));
        let bound = sql::bind(typed, params, &value, Dialect::Sqlite)?;
        Ok(self.with_secrets(bound))
    }

    /// Like [`Known::bind`] for a statement written in a script, where `{{x}}` is not replaced.
    pub fn bind_as_written(&self, typed: &str, params: &[Cell]) -> Result<Bound, Trouble> {
        let bound = sql::bind_as_written(typed, params, Dialect::Sqlite)?;
        Ok(self.with_secrets(bound))
    }

    fn with_secrets(&self, mut bound: Bound) -> Bound {
        let params: Vec<String> = bound.params.iter().map(Cell::to_text).collect();
        let all = [
            &self.scopes.local,
            &self.scopes.data,
            &self.scopes.environment,
            &self.scopes.collection,
            &self.scopes.globals,
        ];
        let secrets = (all.into_iter())
            .flat_map(|scope| &scope.values)
            .filter(|variable| variable.kind.as_deref() == Some("secret") && !variable.disabled)
            .map(|variable| value_in_request(&variable.value))
            .chain(self.given.take())
            .filter(|secret| !secret.is_empty())
            .filter(|secret| {
                // A value placed between quotes has its own quotes doubled.
                bound.sql.contains(&secret.replace('\'', "''"))
                    || bound.sql.contains(&secret.replace('"', "\"\""))
                    || bound.sql.contains(secret)
                    || params.iter().any(|param| param.contains(secret))
            })
            .collect();
        bound.secrets = secrets;
        bound
    }
}
