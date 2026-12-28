//! Property Transfer: take part of a response (or a property) and put it into a property or a later request.

use serde_json::Value;

use super::expand::Owner;
use crate::{
    legacy::{
        paths::{self, JsonStep, XPathResult},
        script::Script,
        short,
    },
    soap::set_content,
    xml::{self, Element},
};

pub struct Transfer {
    pub name: String,
    pub source_step: String,
    /// `Response`, `Request`, or a property name.
    pub source_type: String,
    pub source_path: String,
    pub target_step: String,
    pub target_type: String,
    pub target_path: String,
}

pub fn read(config: &Element) -> Vec<Transfer> {
    config
        .children_named("transfers")
        .filter(|one| one.value("disabled") != "true" && one.child_text("disabled") != "true")
        .map(|one| {
            let text = |name: &str| one.child_text(name).trim().to_owned();
            Transfer {
                name: text("name"),
                source_step: text("sourceStep"),
                source_type: text("sourceType"),
                source_path: text("sourcePath"),
                target_step: text("targetStep"),
                target_type: text("targetType"),
                target_path: text("targetPath"),
            }
        })
        .collect()
}

/// `#TestCase#` and similar levels.
pub fn level(step: &str, suite: usize, case: usize) -> Option<Owner> {
    match step {
        "#Project#" => Some(Owner::Project),
        "#TestSuite#" => Some(Owner::Suite(suite)),
        "#TestCase#" => Some(Owner::Case(suite, case)),
        _ => None,
    }
}

/// The expression taking a value from the response by a JSONPath or XPath, `None` for a path not understood.
pub fn from_response(script: &mut Script, path: &str) -> Option<String> {
    let path = path.trim();
    if path.is_empty() {
        return Some("pm.response.text()".into());
    }
    if path.starts_with('$') && !path.contains("//") {
        let steps = paths::json_path(path)?;
        let value = script.json_value("pm.response.json()", &steps);
        return Some(script.as_text(&value));
    }
    let found = paths::xpath(path)?;
    let value = script.xpath("pm.response.text()", &found);
    Some(match found.result {
        XPathResult::Values => value,
        _ => format!("String({value})"),
    })
}

/// Put `{{variable}}` where `path` points in the body. `false` when the spot is not found.
pub fn into_body(body: &mut String, path: &str, variable: &str) -> bool {
    let placeholder = format!("{{{{{variable}}}}}");
    if body.trim_start().starts_with('<') {
        return into_xml(body, path, &placeholder);
    }
    let Some(steps) = paths::json_path(path) else {
        return false;
    };
    let Ok(mut value) = serde_json::from_str::<Value>(body) else {
        return false;
    };
    let mut slot = &mut value;
    for step in &steps {
        let next = match step {
            JsonStep::Key(name) => slot.get_mut(name.as_str()),
            JsonStep::Index(index) => usize::try_from(*index).ok().and_then(|at| slot.get_mut(at)),
            _ => None,
        };
        let Some(next) = next else {
            return false;
        };
        slot = next;
    }
    *slot = placeholder.into();
    *body = serde_json::to_string_pretty(&value).unwrap_or_default();
    true
}

/// Follow element names only, with an index when given.
fn into_xml(body: &mut String, path: &str, placeholder: &str) -> bool {
    let Some(found) = paths::xpath(path) else {
        return false;
    };
    let Ok(document) = xml::parse(body.as_bytes()) else {
        return false;
    };
    let Value::Array(steps) = found.steps else {
        return false;
    };
    let root = &document.root;
    let mut matched: Vec<&Element> = vec![];
    for (index, step) in steps.iter().enumerate() {
        let Some([axis, name, rest @ ..]) = step.as_array().map(Vec::as_slice) else {
            return false;
        };
        let pool: Vec<&Element> = match (index, axis.as_str()) {
            (0, Some("//")) => std::iter::once(root).chain(root.descendants()).collect(),
            (0, _) => vec![root],
            (_, Some("//")) => matched.iter().flat_map(|one| one.descendants()).collect(),
            _ => matched.iter().flat_map(|one| one.elements()).collect(),
        };
        matched = pool
            .into_iter()
            .filter(|one| name == "*" || name.as_str() == Some(&one.name))
            .collect();
        if let Some(number) = rest.first().and_then(Value::as_u64) {
            matched = matched
                .into_iter()
                .skip(number.saturating_sub(1) as usize)
                .take(1)
                .collect();
        }
    }
    let Some(target) = matched.first() else {
        return false;
    };
    *body = set_content(body, target, placeholder, true);
    true
}

impl Transfer {
    /// The name used in notes.
    pub fn title(&self) -> String {
        match self.name.as_str() {
            "" => short(&self.source_path),
            name => name.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_put_where_the_path_points() {
        let mut body =
            "<e:Envelope xmlns:e='u'><e:Body><a><id>1</id><id>2</id><x/></a></e:Body></e:Envelope>"
                .to_owned();
        assert!(into_body(
            &mut body,
            "declare namespace a='u'; //a:id[2]",
            "v"
        ));
        assert!(into_body(&mut body, "//x", "w"));
        assert!(
            body.contains("<a><id>1</id><id>{{v}}</id><x>{{w}}</x></a>"),
            "{body}"
        );
        assert!(!into_body(&mut body, "//missing", "v"));
        let mut json = r#"{"a":[{"b":1}]}"#.to_owned();
        assert!(into_body(&mut json, "$.a[0].b", "v"));
        assert!(json.contains("\"b\": \"{{v}}\""), "{json}");
        assert!(!into_body(&mut json, "$.z", "v"));
    }
}
