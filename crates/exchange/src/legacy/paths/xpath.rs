//! XPath into steps over an XML tree, with the outermost comparison.

use serde_json::{Value, json};

use super::{closing, quoted};

#[derive(Debug, PartialEq)]
pub enum XPathResult {
    /// Text of the nodes found.
    Values,
    Count,
    Exists,
}

#[derive(Debug, PartialEq)]
pub struct XPath {
    pub steps: Value,
    pub result: XPathResult,
    /// `//total > 10`: the whole expression is true or false. The operator is written as in JavaScript.
    pub compare: Option<(&'static str, Value)>,
}

pub fn xpath(path: &str) -> Option<XPath> {
    let mut path = path.trim();
    // A namespace declaration only sets a prefix, and prefixes are ignored when searching.
    while path.starts_with("declare ") {
        let end = path.find(';')?;
        path = path[end + 1..].trim_start();
    }
    let (mut path, compare) = comparison(path)?;
    let mut result = XPathResult::Values;
    for (function, kind) in [
        ("count", XPathResult::Count),
        ("exists", XPathResult::Exists),
        ("boolean", XPathResult::Exists),
        ("string", XPathResult::Values),
        ("data", XPathResult::Values),
    ] {
        if let Some(inside) = path
            .strip_prefix(function)
            .and_then(|rest| rest.trim_start().strip_prefix('('))
            .and_then(|rest| rest.strip_suffix(')'))
        {
            path = inside.trim();
            result = kind;
            break;
        }
    }
    let steps = location(path)?;
    Some(XPath {
        steps: Value::Array(steps),
        result,
        compare,
    })
}

type Comparison = Option<(&'static str, Value)>;

/// Split off the outermost comparison of an expression.
fn comparison(path: &str) -> Option<(&str, Comparison)> {
    let mut depth = 0;
    let mut quote = None;
    for (at, letter) in path.char_indices() {
        match (quote, letter) {
            (Some(open), letter) if letter == open => quote = None,
            (Some(_), _) => {}
            (None, '\'' | '"') => quote = Some(letter),
            (None, '[' | '(') => depth += 1,
            (None, ']' | ')') => depth -= 1,
            (None, '=' | '!' | '<' | '>') if depth == 0 => {
                let rest = &path[at..];
                let (written, operator) = [
                    (">=", ">="),
                    ("<=", "<="),
                    ("!=", "!=="),
                    (">", ">"),
                    ("<", "<"),
                    ("=", "==="),
                ]
                .into_iter()
                .find(|(written, _)| rest.starts_with(written))?;
                let right = rest[written.len()..].trim();
                let value = match quoted(right) {
                    Some(text) => json!(text),
                    None => json!(right.parse::<f64>().ok()?),
                };
                return Some((path[..at].trim_end(), Some((operator, value))));
            }
            _ => {}
        }
    }
    Some((path, None))
}

fn location(path: &str) -> Option<Vec<Value>> {
    let mut rest = path;
    let mut steps = vec![];
    while !rest.is_empty() {
        let axis = if let Some(after) = rest.strip_prefix("//") {
            rest = after;
            "//"
        } else {
            rest = rest.strip_prefix('/').unwrap_or(rest);
            "/"
        };
        let mut end = rest.len();
        let mut depth = 0;
        let mut quote = None;
        for (at, letter) in rest.char_indices() {
            match (quote, letter) {
                (Some(open), letter) if letter == open => quote = None,
                (Some(_), _) => {}
                (None, '\'' | '"') => quote = Some(letter),
                (None, '[') => depth += 1,
                (None, ']') => depth -= 1,
                (None, '/') if depth == 0 => {
                    end = at;
                    break;
                }
                _ => {}
            }
        }
        let (step, after) = rest.split_at(end);
        rest = after;
        let (name, predicates) = step.split_at(step.find('[').unwrap_or(step.len()));
        let name = name.trim();
        if name == "text()" && predicates.is_empty() && rest.is_empty() {
            break;
        }
        if let Some(attribute) = name.strip_prefix('@') {
            let attribute = plain_name(attribute)?;
            if !rest.is_empty() || !predicates.is_empty() {
                return None;
            }
            steps.push(json!(["@", attribute]));
            break;
        }
        let mut one = vec![json!(axis), json!(plain_name(name)?)];
        let mut predicates = predicates;
        while let Some(inside) = predicates.strip_prefix('[') {
            let close = closing(inside)?;
            one.push(predicate(inside[..close].trim())?);
            predicates = inside[close + 1..].trim_start();
        }
        steps.push(Value::Array(one));
    }
    (!steps.is_empty()).then_some(steps)
}

/// A name without its namespace prefix.
fn plain_name(name: &str) -> Option<&str> {
    // `axis::name` walks the tree in a way the script cannot follow.
    if name.contains("::") {
        return None;
    }
    let name = name.rsplit(':').next()?.trim();
    let fits = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-' | '.');
    (name == "*" || (!name.is_empty() && name.chars().all(fits))).then_some(name)
}

/// `[2]`, `[@id='1']` hay `[name='An']`.
fn predicate(inside: &str) -> Option<Value> {
    if let Ok(index) = inside.parse::<u32>() {
        return Some(json!(index));
    }
    let (left, right) = inside.split_once('=')?;
    let left = left.trim();
    let left = left.strip_suffix("/text()").unwrap_or(left);
    let name = match left.strip_prefix('@') {
        Some(attribute) => format!("@{}", plain_name(attribute)?),
        // The text of the current node itself.
        None if left == "text()" || left == "." => ".".to_owned(),
        None => plain_name(left)?.to_owned(),
    };
    let right = right.trim();
    let value = quoted(right).or_else(|| right.parse::<f64>().is_ok().then_some(right))?;
    Some(json!([name, value]))
}
