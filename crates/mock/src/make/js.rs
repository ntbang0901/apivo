//! Writes a JSON value as compact JavaScript that is easy to edit by hand.

use serde_json::Value;

/// Lines longer than this are wrapped.
const WIDTH: usize = 100;

pub(super) fn text(value: &str) -> String {
    Value::from(value).to_string()
}

fn key(name: &str) -> String {
    let plain = name.starts_with(|first: char| first.is_ascii_alphabetic() || "_$".contains(first))
        && name
            .chars()
            .all(|one| one.is_ascii_alphanumeric() || "_$".contains(one));
    // Written bare, `__proto__` would change the prototype instead of becoming a key.
    if name == "__proto__" {
        format!("[{}]", text(name))
    } else if plain {
        name.to_owned()
    } else {
        text(name)
    }
}

fn inline(value: &Value) -> String {
    match value {
        Value::Array(items) => {
            let items: Vec<_> = items.iter().map(inline).collect();
            format!("[{}]", items.join(", "))
        }
        Value::Object(fields) if fields.is_empty() => "{}".into(),
        Value::Object(fields) => {
            let fields: Vec<_> = fields
                .iter()
                .map(|(name, one)| format!("{}: {}", key(name), inline(one)))
                .collect();
            format!("{{ {} }}", fields.join(", "))
        }
        other => other.to_string(),
    }
}

/// `indent` is the number of spaces at the start of the line being written.
pub(super) fn literal(value: &Value, indent: usize) -> String {
    let short = inline(value);
    if indent + short.len() <= WIDTH {
        return short;
    }
    let inside = indent + 2;
    let pad = " ".repeat(inside);
    let (open, close, lines): (_, _, Vec<String>) = match value {
        Value::Array(items) => {
            let lines = items
                .iter()
                .map(|one| format!("{pad}{},\n", literal(one, inside)));
            ('[', ']', lines.collect())
        }
        Value::Object(fields) => {
            let lines = fields
                .iter()
                .map(|(name, one)| format!("{pad}{}: {},\n", key(name), literal(one, inside)));
            ('{', '}', lines.collect())
        }
        _ => return short,
    };
    format!("{open}\n{}{}{close}", lines.concat(), " ".repeat(indent))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::literal;

    #[test]
    fn short_values_stay_on_one_line_and_odd_keys_are_quoted() {
        assert_eq!(
            literal(&json!({ "a": 1, "b-c": [true, null], "__proto__": {} }), 0),
            r#"{ a: 1, "b-c": [true, null], ["__proto__"]: {} }"#
        );
        let long = literal(&json!([{ "name": "x".repeat(120) }]), 2);
        assert!(long.starts_with("[\n    {\n      name: "), "{long}");
        assert!(long.ends_with(",\n    },\n  ]"), "{long}");
    }
}
