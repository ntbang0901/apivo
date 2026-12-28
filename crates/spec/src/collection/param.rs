//! Write parameter values according to `style` and `explode`.

use s1post_store::Field;
use serde_json::Value as Json;

use super::Builder;
use crate::{
    model::{ExampleValue, Param, Style, essence, is_json},
    read::Node,
    schema::Side,
};

/// A longer list of values is not spelled out in the description.
const MOST_CHOICES: usize = 20;

impl<'a> Builder<'_, 'a> {
    /// The sample value of one parameter.
    pub(super) fn param_value(&self, param: &Param<'a>) -> Json {
        let sampler = self.sampler(Side::Request);
        if !self.settings.types {
            let written = param.examples.iter().map(|example| match example.value {
                ExampleValue::Data(node) => sampler.written(node, param.schema),
                ExampleValue::Raw(text) => (Json::String(text.to_owned()), true),
            });
            let written: Vec<(Json, bool)> = written.collect();
            let valid = written.iter().find(|(_, is_valid)| *is_valid);
            // Text that does not fit the type, such as `1,2,3` for an array, is usually a ready-made form of the value.
            let text = || written.iter().find(|(value, _)| !is_nested(value));
            if let Some((value, _)) = valid.or_else(text) {
                return value.clone();
            }
        }
        let known = param.schema.filter(|schema| {
            let shape = self.schemas.shape(&[schema]);
            shape.main_type().is_some() || self.schemas.authors(schema)
        });
        match known {
            Some(schema) => self.sampler(Side::Request).sample(schema),
            None if self.settings.types => Json::String("<string>".into()),
            None => Json::String("string".into()),
        }
    }

    /// The description, with the accepted values when there are only a few.
    pub(super) fn describe(&self, param: &Param<'a>) -> String {
        let choices = param.schema.map(|schema| {
            let shape = self.schemas.shape(&[schema]);
            let items = shape
                .find("items")
                .map(|items| self.schemas.shape(&[items]));
            let own = shape.find("enum");
            let list = own.or_else(|| items?.find("enum"));
            let list = list.map(Node::list).unwrap_or_default();
            list.iter().filter_map(Node::plain).collect::<Vec<_>>()
        });
        let text = with_choices(param.description, &choices.unwrap_or_default());
        match param.is_deprecated {
            true => format!("Deprecated. {text}").trim_end().to_owned(),
            false => text,
        }
    }

    /// The rows of the parameter in the query or form table.
    pub(super) fn rows(&self, param: &Param<'a>, value: &Json) -> Vec<Field> {
        let description = self.describe(param);
        let row = |(name, value): (String, String)| Field {
            description: description.clone(),
            enabled: param.is_required || self.settings.optional,
            ..Field::new(name, value)
        };
        pairs(param, value).into_iter().map(row).collect()
    }
}

pub(super) fn with_choices(description: &str, choices: &[&str]) -> String {
    let description = description.trim();
    if choices.len() < 2 {
        return description.to_owned();
    }
    let shown = &choices[..choices.len().min(MOST_CHOICES)];
    let more = if shown.len() < choices.len() {
        " | …"
    } else {
        ""
    };
    let list = format!("({}{more})", shown.join(" | "));
    match description {
        "" => list,
        description => format!("{description} {list}"),
    }
}

fn is_nested(value: &Json) -> bool {
    matches!(value, Json::Array(_) | Json::Object(_))
}

/// A value on its own: text without quotes, nested things written as JSON.
pub(super) fn plain(value: &Json) -> String {
    match value {
        Json::Null => String::new(),
        Json::String(text) => text.clone(),
        value => value.to_string(),
    }
}

/// Name and value pairs of a query, form or cookie parameter.
pub(super) fn pairs(param: &Param, value: &Json) -> Vec<(String, String)> {
    let one = |text: String| vec![(param.name.to_owned(), text)];
    if param.media.is_some() {
        return one(in_media(param, value));
    }
    match value {
        Json::Array(items) if param.style == Style::DeepObject || param.explodes => {
            if items.is_empty() {
                return one(String::new());
            }
            let items = items
                .iter()
                .map(|item| (param.name.to_owned(), plain(item)));
            items.collect()
        }
        Json::Object(map) if param.style == Style::DeepObject => {
            let mut found = vec![];
            for (key, value) in map {
                deep(format!("{}[{key}]", param.name), value, &mut found);
            }
            found
        }
        Json::Object(map) if param.explodes => {
            let entries = map.iter();
            entries
                .map(|(key, value)| (key.clone(), plain(value)))
                .collect()
        }
        value => one(joined(param, value)),
    }
}

/// `a[b][c]=1`: APIs using `deepObject` still understand it although the standard says nothing about a second level.
fn deep(name: String, value: &Json, found: &mut Vec<(String, String)>) {
    match value {
        Json::Object(map) => {
            for (key, value) in map {
                deep(format!("{name}[{key}]"), value, found);
            }
        }
        Json::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                deep(format!("{name}[{index}]"), item, found);
            }
        }
        value => found.push((name, plain(value))),
    }
}

/// A path or header value, which has only one place to be written.
pub(super) fn spread(param: &Param, value: &Json) -> String {
    if param.media.is_some() {
        return in_media(param, value);
    }
    let name = param.name;
    match (param.style, value) {
        (Style::Matrix, Json::Array(items)) if param.explodes => {
            let items = items.iter().map(|item| format!("{name}={}", plain(item)));
            items.collect::<Vec<_>>().join(";")
        }
        (Style::Matrix, Json::Object(map)) if param.explodes => equals(map, ";"),
        (Style::Matrix, value) => format!("{name}={}", joined(param, value)),
        (Style::Label, Json::Array(items)) if param.explodes => {
            items.iter().map(plain).collect::<Vec<_>>().join(".")
        }
        (Style::Label, Json::Object(map)) if param.explodes => equals(map, "."),
        (_, Json::Object(map)) if param.explodes => equals(map, ","),
        (_, value) => joined(param, value),
    }
}

fn equals(map: &serde_json::Map<String, Json>, between: &str) -> String {
    let entries = map
        .iter()
        .map(|(key, value)| format!("{key}={}", plain(value)));
    entries.collect::<Vec<_>>().join(between)
}

fn joined(param: &Param, value: &Json) -> String {
    let between = match param.style {
        Style::Spaces => " ",
        Style::Tabs => "\t",
        Style::Pipes => "|",
        _ => ",",
    };
    match value {
        Json::Array(items) => items.iter().map(plain).collect::<Vec<_>>().join(between),
        Json::Object(map) => {
            let words = map
                .iter()
                .flat_map(|(key, value)| [key.clone(), plain(value)]);
            words.collect::<Vec<_>>().join(between)
        }
        value => plain(value),
    }
}

fn in_media(param: &Param, value: &Json) -> String {
    let kind = essence(param.media.unwrap_or_default());
    // Sample text for JSON content is usually ready-made JSON already.
    let is_ready = matches!(value, Json::String(text) if text.starts_with(['{', '[', '"']));
    if is_json(&kind) && !is_ready {
        return value.to_string();
    }
    plain(value)
}
