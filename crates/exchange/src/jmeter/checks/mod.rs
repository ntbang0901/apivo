//! Extractor, assertion và script của JMeter thành script `pm`.

mod assertions;
mod extractors;

use super::{
    functions::{Found, expand},
    jsr,
    plan::{Node, prop},
};
use crate::legacy::{
    check,
    script::{Script, literal},
    secrets,
    variables::Variables,
};

pub struct Checks<'s> {
    pub before: &'s mut Script,
    pub after: &'s mut Script,
    pub found: &'s mut Found,
    pub variables: &'s mut Variables,
    pub notes: Vec<String>,
    /// Code không chuyển được, giữ trong mô tả của request.
    pub kept: Vec<String>,
}

const BODY: &str = "pm.response.text()";

/// Đoạn của người dùng viết. Có `return` thì bọc thành hàm, để nó không cắt ngang những phép kiểm
/// đứng sau trong cùng script.
fn wrapped(code: &str) -> String {
    match code.contains("return") {
        true => format!("(() => {{\n  {}\n}})();", code.replace('\n', "\n  ")),
        false => block(code),
    }
}

/// Chữ nhiều dòng trong một khối, để biến tạm của các extractor không đụng nhau.
fn block(code: &str) -> String {
    format!("{{\n  {}\n}}", code.replace('\n', "\n  "))
}

fn set(name: &str, value: &str) -> String {
    format!("pm.collectionVariables.set({}, {value});", quoted(name))
}

fn quoted(text: &str) -> String {
    serde_json::Value::String(text.to_owned()).to_string()
}

/// Cờ viết đầu biểu thức của Java, như `(?i)`, thành cờ của JavaScript.
fn java_regex(pattern: &str) -> (&str, String) {
    let Some(rest) = pattern.strip_prefix("(?") else {
        return (pattern, String::new());
    };
    match rest.split_once(')') {
        Some((flags, rest)) if !flags.is_empty() && flags.chars().all(|c| "ims".contains(c)) => {
            (rest, flags.to_owned())
        }
        _ => (pattern, String::new()),
    }
}

fn regex(pattern: &str, more: &str) -> String {
    let (pattern, flags) = java_regex(pattern);
    new_regexp(pattern, &format!("{more}{flags}"))
}

fn new_regexp(pattern: &str, flags: &str) -> String {
    if flags.is_empty() {
        format!("new RegExp({})", literal(pattern))
    } else {
        format!("new RegExp({}, '{flags}')", literal(pattern))
    }
}

impl Checks<'_> {
    fn text(&mut self, node: &Node, name: &str) -> String {
        expand(prop(node.element, name).trim(), self.found)
    }

    /// Script JSR223, BeanShell: dịch được thì dịch, không thì giữ lại trong mô tả.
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
                    "script nằm trong file {file} nên không chuyển được"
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
                "script \"{}\" có lỗi cú pháp ({reason}) nên không đưa vào, code nằm trong mô tả",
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
                        "{kind} \"{}\" không chuyển được, code nằm trong mô tả",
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
