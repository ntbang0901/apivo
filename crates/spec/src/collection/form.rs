use s1post_store::{Field, PartDoc, PartKind};
use serde_json::Value as Json;

use super::{Builder, body::Sample, param};
use crate::{
    model::{Content, ExampleValue, Param, Place, Style, essence, is_json},
    read::Node,
    schema::Side,
};

pub(super) fn is_form(kind: &str) -> bool {
    kind == "application/x-www-form-urlencoded" || kind.starts_with("multipart/")
}

/// One field of a form and its sample value.
struct Cell<'a> {
    param: Param<'a>,
    value: Json,
    is_file: bool,
    /// Own media type of this part in multipart.
    media: String,
}

impl<'a> Builder<'_, 'a> {
    pub(super) fn form(&self, content: &Content<'a>, sample: &Sample) -> Vec<Field> {
        let cells = self.cells(content, sample);
        let rows = cells
            .iter()
            .flat_map(|cell| self.rows(&cell.param, &cell.value));
        rows.collect()
    }

    pub(super) fn parts(&self, content: &Content<'a>, sample: &Sample) -> Vec<PartDoc> {
        let mut parts = vec![];
        for cell in self.cells(content, sample) {
            let enabled = cell.param.is_required || self.settings.optional;
            let part = PartDoc {
                name: cell.param.name.to_owned(),
                description: self.describe(&cell.param),
                content_type: cell.media,
                enabled,
                ..PartDoc::default()
            };
            if cell.is_file {
                parts.push(PartDoc {
                    kind: PartKind::File,
                    ..part
                });
                continue;
            }
            for (name, value) in param::pairs(&cell.param, &cell.value) {
                parts.push(PartDoc {
                    name,
                    value,
                    ..part.clone()
                });
            }
        }
        parts
    }

    fn cells(&self, content: &Content<'a>, sample: &Sample) -> Vec<Cell<'a>> {
        if !content.fields.is_empty() {
            let cell = |param: &Param<'a>| Cell {
                value: self.param_value(param),
                is_file: param.schema.is_some_and(|one| self.schemas.is_file(one)),
                media: String::new(),
                param: param.clone(),
            };
            return content.fields.iter().map(cell).collect();
        }
        let (Some(schema), Sample::Data(value)) = (content.schema, sample) else {
            return vec![];
        };
        let shape = self.schemas.shape_of(value, &[schema], Side::Request);
        let mut cells = vec![];
        for (name, nodes) in shape.properties() {
            if self.schemas.is_hidden(&nodes, Side::Request) {
                continue;
            }
            let node = nodes[0];
            let value = value.get(name).cloned();
            let value = value.unwrap_or_else(|| self.sampler(Side::Request).sample(node));
            cells.push(self.cell(content, name, node, shape.requires(name), value));
        }
        for (name, value) in value.as_object().into_iter().flatten() {
            if !cells.iter().any(|cell| cell.param.name == name) {
                cells.extend(self.unknown_cell(content, schema, name, value.clone()));
            }
        }
        cells
    }

    /// Fields present in the example that the schema does not name.
    fn unknown_cell(
        &self,
        content: &Content<'a>,
        schema: &'a Node,
        name: &str,
        value: Json,
    ) -> Option<Cell<'a>> {
        let mut entries = content
            .examples
            .iter()
            .flat_map(|example| match example.value {
                ExampleValue::Data(node) => node.entries(),
                ExampleValue::Raw(_) => &[],
            });
        let (name, _) = entries.find(|(key, _)| **key == *name)?;
        Some(self.cell(content, name, schema, true, value))
    }

    fn cell(
        &self,
        content: &Content<'a>,
        name: &'a str,
        node: &'a Node,
        is_required: bool,
        value: Json,
    ) -> Cell<'a> {
        let encoding = content.encodings.iter().find(|(known, _)| *known == name);
        let encoding = encoding.map(|(_, one)| *one).unwrap_or_default();
        let shape = self.schemas.shape(&[node]);
        let is_own = encoding.style.is_some() || encoding.explodes.is_some();
        let style = encoding.style.unwrap_or(Style::Form);
        let nested = value.is_object()
            || value
                .as_array()
                .is_some_and(|items| items.iter().any(|item| item.is_object() || item.is_array()));
        let is_multipart = content.kind().starts_with("multipart/");
        let media = encoding.media.filter(|media| !media.contains([',', '*']));
        // With nothing said, an object travels as JSON.
        let as_json = nested && !is_own;
        let json = media
            .filter(|media| is_json(&essence(media)))
            .unwrap_or("application/json");
        let is_file = self.schemas.is_file(node)
            || shape
                .find("items")
                .is_some_and(|items| self.schemas.is_file(items));
        Cell {
            is_file: is_file && is_multipart,
            media: match media {
                Some(media) => media.to_owned(),
                None if as_json && is_multipart => json.to_owned(),
                None => String::new(),
            },
            param: Param {
                name,
                place: Place::Query,
                is_required,
                is_deprecated: shape
                    .find("deprecated")
                    .is_some_and(|one| one.plain() == Some("true")),
                description: shape
                    .find("description")
                    .and_then(Node::plain)
                    .unwrap_or_default(),
                style,
                explodes: encoding.explodes.unwrap_or(style == Style::Form),
                media: as_json.then_some(json),
                schema: Some(node),
                examples: vec![],
            },
            value,
        }
    }
}
