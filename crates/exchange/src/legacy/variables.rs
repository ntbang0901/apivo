//! Variables of the collection being built. Values that look like passwords or tokens become secret variables, so they do not
//! sit in workspace files.

use std::collections::HashMap;

use s1post_store::VariableDoc;

use crate::looks_secret;

#[derive(Default)]
pub struct Variables {
    pub list: Vec<VariableDoc>,
    /// Secret values and the variables holding them, to remove copies of the values elsewhere.
    pub secrets: Vec<(String, String)>,
    /// The largest number appended after each name.
    numbers: HashMap<String, usize>,
}

/// Remove characters that break `{{name}}`.
pub fn clean(name: &str) -> String {
    let name: String = name
        .chars()
        .map(|letter| match letter {
            '{' | '}' | '|' | '\n' | '\r' => '_',
            letter => letter,
        })
        .collect();
    name.trim().trim_start_matches(['$', '?']).to_owned()
}

impl Variables {
    fn find(&self, name: &str) -> Option<&VariableDoc> {
        self.list.iter().find(|one| one.name == name)
    }

    pub fn has(&self, name: &str) -> bool {
        self.find(name).is_some()
    }

    /// Add a variable. A name taken by another value gets a number. Returns the name used.
    pub fn add(&mut self, name: &str, value: &str) -> String {
        let secret = looks_secret(name, value);
        self.insert(name, value, secret)
    }

    /// Like `add`, but always a secret variable.
    pub fn secret(&mut self, name: &str, value: &str) -> String {
        if !value.is_empty()
            && let Some((_, known)) = self.secrets.iter().find(|(known, _)| known == value)
        {
            return known.clone();
        }
        self.insert(name, value, true)
    }

    fn insert(&mut self, name: &str, value: &str, secret: bool) -> String {
        let name = clean(name);
        let is_numbered = |one: &str| {
            let number = one
                .strip_prefix(&name)
                .and_then(|rest| rest.strip_prefix('_'));
            number.is_some_and(|number| number.parse::<usize>().is_ok())
        };
        let same = self.list.iter().find(|one| {
            one.secret == secret
                && one.value.as_ref().and_then(|value| value.as_str()) == Some(value)
                && (one.name == name || is_numbered(&one.name))
        });
        if let Some(same) = same {
            return same.name.clone();
        }
        let mut free = name.clone();
        // Keep counting from the numbers used: a large test plan has thousands of values with one name.
        let mut number = self.numbers.get(&name).copied().unwrap_or(1);
        while self.has(&free) {
            number += 1;
            free = format!("{name}_{number}");
        }
        self.numbers.insert(name, number);
        self.list.push(VariableDoc {
            secret,
            ..VariableDoc::new(&free, value)
        });
        if secret && !value.is_empty() {
            self.secrets.push((value.to_owned(), free.clone()));
        }
        free
    }

    /// The value of a field called `name`: a secret written directly is replaced by a variable name.
    pub fn hide(&mut self, name: &str, value: &str) -> String {
        let is_literal = !value.trim().is_empty() && !value.contains("{{");
        if !is_literal || !looks_secret(name, value) {
            return value.to_owned();
        }
        format!("{{{{{}}}}}", self.secret(name, value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_stay_apart_and_secrets_are_hidden() {
        let mut variables = Variables::default();
        assert_eq!(variables.add("id", "1"), "id");
        assert_eq!(variables.add("id", "1"), "id");
        assert_eq!(variables.add("id", "2"), "id_2");
        assert_eq!(variables.add("id", "3"), "id_3");
        assert_eq!(variables.add("id", "2"), "id_2");
        assert_eq!(variables.hide("password", "s3cr3t"), "{{password}}");
        assert_eq!(variables.hide("pwd", "s3cr3t"), "{{password}}");
        assert_eq!(variables.hide("password", "{{x}}"), "{{x}}");
        assert_eq!(variables.hide("name", "s3cr3t"), "s3cr3t");
        assert!(variables.list[3].secret);
        assert_eq!(clean("${a|b}"), "_a_b_");
    }
}
