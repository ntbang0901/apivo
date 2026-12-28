//! Variable syntax of `.http` files into that of s1post.

use std::collections::HashMap;

use s1post_store::id_from;

use super::generators;
use crate::foreign;

/// What a `{{ }}` can refer to in the file being read.
#[derive(Default)]
pub(super) struct Names {
    /// Request names given with `# @name`, and their IDs.
    pub requests: HashMap<String, String>,
    /// Variables taken from environment variables or the `.env` file.
    pub outside: Vec<String>,
    /// What could not be converted, waiting to become notes.
    pub lost: Vec<String>,
    /// Statements setting variables that the pre-request script of the current request must run. `None` when the text
    /// being rewritten belongs to no request, so there is no script to set them.
    pub setup: Option<Vec<String>>,
}

pub(super) fn id_of(file: &str, name: &str) -> String {
    id_from(&format!("{file}#{name}"))
}

impl Names {
    pub fn convert(&mut self, text: &mut String) {
        if text.contains("{{") {
            *text = foreign::rewrite(text, "{{", "}}", &mut |inside| self.one(inside));
        }
    }

    fn one(&mut self, inside: &str) -> Option<String> {
        let inside = inside.trim();
        if let Some(system) = inside.strip_prefix('$') {
            let found = self.system(system);
            if found.is_none() {
                self.lost.push(format!("{{{{{inside}}}}}"));
            }
            return found;
        }
        // `{{%name}}` is encoded for use in a URL.
        if let Some(name) = inside.strip_prefix('%') {
            return Some(format!("{{{{{name} | url}}}}"));
        }
        self.response(inside)
    }

    /// `{{login.response.body.$.token}}`
    fn response(&mut self, inside: &str) -> Option<String> {
        let (name, rest) = inside.split_once('.')?;
        let id = self.requests.get(name)?;
        let found = rest.strip_prefix("response.").and_then(|rest| {
            if let Some(path) = rest.strip_prefix("body.") {
                // XPath has no equivalent.
                match path {
                    "*" => Some(String::new()),
                    path if path.starts_with('$') => Some(path.to_owned()),
                    path if path.starts_with('/') => None,
                    path => Some(format!("$.{path}")),
                }
            } else {
                rest.strip_prefix("headers.")
                    .map(|header| format!("header:{header}"))
            }
        });
        let reference = found.and_then(|path| foreign::response_ref(name, id, &path, "auto"));
        if reference.is_none() && (rest.starts_with("response") || rest.starts_with("request")) {
            self.lost.push(format!("{{{{{inside}}}}}"));
        }
        reference
    }

    fn system(&mut self, system: &str) -> Option<String> {
        // `random.integer(1, 10)` has a space inside the parentheses.
        let (name, argument) = match system.contains('(') {
            true => (system, ""),
            false => system.split_once(' ').unwrap_or((system, "")),
        };
        let argument = argument.trim();
        let outside = |name: &str, names: &mut Vec<String>| {
            let name = name.trim_start_matches('%');
            names.push(name.to_owned());
            format!("{{{{{name}}}}}")
        };
        if let Some(variable) = name.strip_prefix("env.") {
            return Some(outside(variable, &mut self.outside));
        }
        match (name, argument) {
            ("processEnv" | "dotenv", name) if !name.is_empty() => {
                Some(outside(name, &mut self.outside))
            }
            ("shared", name) if !name.is_empty() => Some(format!("{{{{{name}}}}}")),
            ("guid" | "uuid" | "random.uuid", "") => Some("{{$guid}}".to_owned()),
            ("random.email", "") => Some("{{$randomEmail}}".to_owned()),
            ("datetime", "iso8601") => Some("{{$isoTimestamp}}".to_owned()),
            ("localDatetime", "iso8601") => {
                Some("{{$isoTimestamp | date('YYYY-MM-DDTHH:mm:ssZ')}}".to_owned())
            }
            (name, "") if s1post_dynamic::generate(&format!("${name}")).is_some() => {
                Some(format!("{{{{${name}}}}}"))
            }
            _ => self.computed(system),
        }
    }

    /// Outside a request there is no script to compute it.
    fn computed(&mut self, system: &str) -> Option<String> {
        let setup = self.setup.as_mut()?;
        let generated = generators::generate(system, setup.len() + 1)?;
        setup.push(generated.setup);
        Some(generated.text)
    }
}
