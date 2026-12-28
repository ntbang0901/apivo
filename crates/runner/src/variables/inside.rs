use std::fs;

use s1post_dynamic::expression::{Context, Expression, Question, ResponseRef, Source};
use s1post_model::substitute;

use super::{Touched, Variables, escape::unescape};
use crate::redact::is_secret_name;

/// Expressions using variables that hold expressions: at most this deep.
const DEEPEST: usize = 10;

/// Larger than this is not a key or token, and putting it in a variable costs many times the memory.
const LARGEST_FILE: u64 = 16 << 20;

/// Where an expression takes values from, remembering which text of the request it sits in.
pub(super) struct Inside<'a> {
    pub variables: &'a Variables<'a>,
    pub token: &'a str,
}

impl Context for Inside<'_> {
    fn variable(&self, name: &str) -> Option<String> {
        let variables = self.variables;
        if is_secret_name(name) {
            variables.touch(Touched::SECRET);
        }
        let lacking = |names: Vec<String>| {
            let mut found = variables.found.borrow_mut();
            let list = found.lacking.entry(self.token.to_owned()).or_default();
            for name in names {
                if !list.contains(&name) {
                    list.push(name);
                }
            }
        };
        let Some(value) = variables.plain(self.token, name) else {
            lacking(vec![name.to_owned()]);
            return None;
        };
        let depth = variables.depth.get();
        if depth >= DEEPEST {
            let reason = format!("variable {name} refers back to itself");
            let mut found = variables.found.borrow_mut();
            found.failed.entry(self.token.to_owned()).or_insert(reason);
            return None;
        }
        variables.depth.set(depth + 1);
        let mut missing = vec![];
        let nested = |name: &str| {
            let value = variables.plain(self.token, name);
            value.or_else(|| match Expression::parse(name)? {
                Ok(expression) => variables.compute(self.token, &expression),
                Err(reason) => {
                    let mut found = variables.found.borrow_mut();
                    found.failed.entry(self.token.to_owned()).or_insert(reason);
                    None
                }
            })
        };
        let value = substitute(&value, &nested, &mut missing);
        variables.depth.set(depth);
        if missing.is_empty() {
            return Some(unescape(&value));
        }
        if !variables.found.borrow().explains(self.token) {
            lacking(missing);
        }
        None
    }

    fn answer(&self, question: &Question) -> Option<String> {
        let variables = self.variables;
        if question.masked {
            variables.touch(Touched::SECRET);
        }
        let given = variables.answers.get(&question.name).cloned();
        // The command line cannot ask anyone, so it takes the answer from a variable named `?One-time code`.
        let given = given.or_else(|| variables.scoped(&format!("?{}", question.name)));
        given.or_else(|| {
            let mut found = variables.found.borrow_mut();
            found
                .questions
                .push((self.token.to_owned(), question.clone()));
            question.default.clone().filter(|_| variables.defaults)
        })
    }

    fn file(&self, path: &str) -> Result<Vec<u8>, String> {
        let real = self
            .variables
            .files
            .resolve(path)
            .map_err(|error| error.to_string())?;
        let size = fs::metadata(&real).map_or(0, |about| about.len());
        if size > LARGEST_FILE {
            return Err(format!("file {path} is too large, $file reads up to 16 MB"));
        }
        fs::read(&real).map_err(|error| format!("could not read file {path}: {error}"))
    }

    fn response(&self, wanted: &ResponseRef) -> Result<Option<String>, String> {
        match self.variables.responses.get(wanted) {
            Some(Ok(value)) => Ok(Some(value.clone())),
            Some(Err(reason)) => Err(reason.clone()),
            None => {
                let mut found = self.variables.found.borrow_mut();
                found.wanted.push((self.token.to_owned(), wanted.clone()));
                Ok(None)
            }
        }
    }
}

/// The name used to guess whether this value is secret.
pub(super) fn label(source: &Source) -> String {
    match source {
        Source::Variable(name) => name.clone(),
        Source::Question(question) => question.name.clone(),
        Source::File(path) => path.rsplit(['/', '\\']).next().unwrap_or(path).to_owned(),
        Source::Response(wanted) => {
            let mut names = wanted
                .path
                .split(|letter: char| !letter.is_alphanumeric() && letter != '_' && letter != '-');
            let last = names.rfind(|name| !name.is_empty());
            last.unwrap_or_default().to_owned()
        }
    }
}
