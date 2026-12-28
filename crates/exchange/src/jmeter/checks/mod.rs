//! JMeter extractors, assertions and scripts into `pm` scripts.

mod assertions;
mod extractors;

use super::{
    functions::{Found, expand},
    jsr,
    plan::{Node, prop},
};
use crate::legacy::{check, script::Script, secrets, variables::Variables};

pub struct Checks<'s> {
    pub before: &'s mut Script,
    pub after: &'s mut Script,
    pub found: &'s mut Found,
    pub variables: &'s mut Variables,
    pub notes: Vec<String>,
    /// Code that could not be converted, kept in the request description.
    pub kept: Vec<String>,
}

const BODY: &str = "pm.response.text()";

/// Code the user wrote. With a `return` it is wrapped in a function, so it does not cut off the checks
/// that follow in the same script.
fn wrapped(code: &str) -> String {
    match code.contains("return") {
        true => format!("(() => {{\n  {}\n}})();", code.replace('\n', "\n  ")),
        false => block(code),
    }
}

/// Multi-line text in a block, so the extractors' temporary variables do not collide.
fn block(code: &str) -> String {
    format!("{{\n  {}\n}}", code.replace('\n', "\n  "))
}

fn set(name: &str, value: &str) -> String {
    format!("pm.collectionVariables.set({}, {value});", quoted(name))
}

fn quoted(text: &str) -> String {
    serde_json::Value::String(text.to_owned()).to_string()
}

impl Checks<'_> {
    fn text(&mut self, node: &Node, name: &str) -> String {
        expand(prop(node.element, name).trim(), self.found)
    }

    /// JSR223 and BeanShell scripts: translated when possible, otherwise kept in the description.
    pub fn code(&mut self, node: &Node, after: bool) {
        let element = node.element;
        let code = [
            "script",
            "BeanShellPostProcessor.query",
            "BeanShellPreProcessor.query",
            "BeanShellAssertion.query",
            "BeanShellSampler.query",
        ]
        .iter()
        .map(|name| prop(element, name))
        .find(|code| !code.trim().is_empty());
        let Some(code) = code else {
            let file = prop(element, "filename");
            if !file.trim().is_empty() {
                self.notes.push(format!(
                    "the script is in file {file}, so it could not be converted"
                ));
            }
            return;
        };
        let language = prop(element, "scriptLanguage").to_ascii_lowercase();
        let is_javascript =
            ["javascript", "ecmascript", "js", "nashorn"].contains(&language.as_str());
        let translated = is_javascript
            .then(|| jsr::translate(&code, after))
            .flatten()
            .map(|code| wrapped(&secrets::hide_script(self.variables, &code)));
        let broken = translated.as_deref().and_then(check::syntax_error);
        if let Some(reason) = &broken {
            self.notes.push(format!(
                "script \"{}\" has a syntax error ({reason}) and was left out; the code is in the \
                 description",
                node.name()
            ));
        }
        match translated.filter(|_| broken.is_none()) {
            Some(code) => {
                let script = if after {
                    &mut *self.after
                } else {
                    &mut *self.before
                };
                script.line(code);
            }
            None => {
                let language = match language.as_str() {
                    "" if node.kind().starts_with("BeanShell") => "java".to_owned(),
                    "" => "groovy".to_owned(),
                    language => language.to_owned(),
                };
                let kind = node.kind();
                if broken.is_none() {
                    self.notes.push(format!(
                        "{kind} \"{}\" could not be converted; the code is in the description",
                        node.name()
                    ));
                }
                self.kept.push(format!(
                    "{kind} \"{}\":\n\n```{language}\n{}\n```",
                    node.name(),
                    secrets::hide_quoted(self.variables, code.trim())
                ));
            }
        }
    }
}
