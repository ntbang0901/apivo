//! JMeter's `${name}` and `${__…}` functions into variables and dynamic variables.

use std::collections::BTreeSet;

use crate::legacy::variables::{Variables, clean};

mod time;

/// What was met while rewriting.
#[derive(Default)]
pub struct Found {
    /// Variable-setting code that must run before the request.
    pub setup: Vec<String>,
    /// Default values of `__P`: name, value.
    pub properties: Vec<(String, String)>,
    pub notes: BTreeSet<String>,
}

pub fn expand(text: &str, found: &mut Found) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("${") {
        out.push_str(&rest[..start]);
        let inside = &rest[start + 2..];
        let Some(end) = matching(inside) else {
            out.push_str(&rest[start..]);
            return out;
        };
        out.push_str(&replace(&inside[..end], found));
        rest = &inside[end + 1..];
    }
    out.push_str(rest);
    out
}

fn matching(text: &str) -> Option<usize> {
    let mut depth = 0;
    for (at, letter) in text.char_indices() {
        match letter {
            '{' => depth += 1,
            '}' if depth == 0 => return Some(at),
            '}' => depth -= 1,
            _ => {}
        }
    }
    None
}

fn braced(name: &str) -> String {
    format!("{{{{{name}}}}}")
}

fn replace(inside: &str, found: &mut Found) -> String {
    if !inside.starts_with("__") {
        return braced(&clean(inside));
    }
    let (name, arguments) = match inside.split_once('(') {
        Some((name, rest)) => (name, rest.strip_suffix(')').unwrap_or(rest)),
        None => (inside, ""),
    };
    let arguments: Vec<&str> = arguments.split(',').map(str::trim).collect();
    let first = arguments.first().copied().unwrap_or_default();
    let is_plain = !arguments.iter().any(|one| one.contains("${"));
    match name {
        "__UUID" => "{{$guid}}".into(),
        "__time" if first.is_empty() => {
            set(found, "time_ms", "String(Date.now())");
            braced("time_ms")
        }
        "__time" if is_plain => {
            let divisor = first.strip_prefix('/').filter(|number| {
                !number.is_empty() && number.bytes().all(|digit| digit.is_ascii_digit())
            });
            let (name, code) = match divisor {
                Some("1000") => (
                    "time_s".to_owned(),
                    "String(Math.floor(Date.now() / 1000))".to_owned(),
                ),
                Some(number) => (
                    format!("time_ms_{number}"),
                    format!("String(Math.floor(Date.now() / {number}))"),
                ),
                None => (
                    format!("time_{first}"),
                    format!(
                        "require('moment')().format({})",
                        quoted(&time::moment(first))
                    ),
                ),
            };
            let given = arguments.get(1).copied().unwrap_or_default();
            assign(found, given, &name, &code)
        }
        "__Random"
            if arguments.len() >= 2
                && arguments[0].parse::<i64>().is_ok()
                && arguments[1].parse::<i64>().is_ok() =>
        {
            let (low, high) = (arguments[0], arguments[1]);
            let given = arguments.get(2).copied().unwrap_or_default();
            let code =
                format!("String(Math.floor(Math.random() * ({high} - {low} + 1)) + Number({low}))");
            assign(found, given, &format!("random_{low}_{high}"), &code)
        }
        "__RandomString" if is_plain && !first.is_empty() => {
            let letters = arguments
                .get(1)
                .copied()
                .filter(|letters| !letters.is_empty())
                .unwrap_or("abcdefghijklmnopqrstuvwxyz");
            let variable = clean(&format!("random_text_{first}"));
            let code = format!(
                "Array.from({{ length: Number({first}) }}, () => {0}[Math.floor(Math.random() * {0}.length)]).join('')",
                quoted(letters)
            );
            set(found, &variable, &code);
            braced(&variable)
        }
        "__P" | "__property" if is_plain && !first.is_empty() => {
            let variable = clean(first);
            // `__P(name, default)`, and `__property(name, variable, default)`.
            let default = match name {
                "__P" => arguments.get(1),
                _ => arguments.get(2),
            };
            let default = default.copied().unwrap_or("1").to_owned();
            found.properties.push((variable.clone(), default));
            found.notes.insert(
                "JMeter properties (__P) became collection variables holding their default values"
                    .into(),
            );
            braced(&variable)
        }
        _ => {
            found.notes.insert(format!(
                "function {name} could not be converted; the text was left as is, so fix it by hand"
            ));
            format!("${{{inside}}}")
        }
    }
}

/// A variable the test plan author named is used by later requests, one the app names is not.
fn assign(found: &mut Found, given: &str, own: &str, code: &str) -> String {
    if given.is_empty() {
        let variable = clean(own);
        set(found, &variable, code);
        return braced(&variable);
    }
    let variable = clean(given);
    let line = format!("pm.collectionVariables.set({}, {code});", quoted(&variable));
    if !found.setup.contains(&line) {
        found.setup.push(line);
    }
    braced(&variable)
}

fn set(found: &mut Found, variable: &str, code: &str) {
    let line = format!("pm.variables.set({}, {code});", quoted(variable));
    if !found.setup.contains(&line) {
        found.setup.push(line);
    }
}

fn quoted(text: &str) -> String {
    serde_json::Value::String(text.to_owned()).to_string()
}

/// Add variables for the `__P`s met.
pub fn declare_properties(found: &mut Found, variables: &mut Variables) {
    for (name, value) in std::mem::take(&mut found.properties) {
        if !variables.has(&name) {
            variables.add(&name, &value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variables_and_common_functions_are_translated() {
        let mut found = Found::default();
        let text = "a=${tên}&id=${__UUID()}&t=${__time()}&r=${__Random(1,9)}&p=${__P(users,5)}&x=${__BeanShell(1+1)}";
        assert_eq!(
            expand(text, &mut found),
            "a={{tên}}&id={{$guid}}&t={{time_ms}}&r={{random_1_9}}&p={{users}}&x=${__BeanShell(1+1)}"
        );
        assert_eq!(found.setup.len(), 2);
        assert_eq!(found.properties, [("users".into(), "5".into())]);
        assert_eq!(found.notes.len(), 2);
        assert_eq!(
            expand("${__time(yyyy-MM-dd)}", &mut found),
            "{{time_yyyy-MM-dd}}"
        );
        assert!(found.setup[2].contains("YYYY-MM-DD"));
        assert_eq!(expand("${a", &mut found), "${a");
    }
}
