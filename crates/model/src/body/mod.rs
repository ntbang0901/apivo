mod form;
mod json;

use serde_json::Value;

use crate::{Extra, Lookup, Param, substitute, substitute::substitute_value};

pub use form::{FormContent, FormPart};

#[derive(Clone, Debug, PartialEq)]
pub enum BodyMode {
    Raw,
    UrlEncoded,
    FormData,
    File,
    GraphQl,
    /// An unknown kind; the name is kept for writing back.
    Other(String),
}

impl BodyMode {
    fn from_name(name: &str) -> Self {
        match name {
            "raw" => Self::Raw,
            "urlencoded" => Self::UrlEncoded,
            "formdata" => Self::FormData,
            "file" => Self::File,
            "graphql" => Self::GraphQl,
            other => Self::Other(other.to_owned()),
        }
    }

    fn name(&self) -> &str {
        match self {
            Self::Raw => "raw",
            Self::UrlEncoded => "urlencoded",
            Self::FormData => "formdata",
            Self::File => "file",
            Self::GraphQl => "graphql",
            Self::Other(name) => name,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BodyDef {
    pub mode: Option<BodyMode>,
    pub raw: Option<String>,
    /// `options.raw.language`: json, xml, text, html, javascript.
    pub language: Option<String>,
    pub urlencoded: Vec<Param>,
    pub formdata: Vec<FormPart>,
    pub file: Option<FileSource>,
    pub graphql: Option<GraphQl>,
    pub disabled: bool,
    pub extra: Extra,
}

#[derive(Clone, Debug, PartialEq)]
pub enum FileSource {
    Path(String),
    Content(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GraphQl {
    pub query: String,
    /// The text the user typed; usually JSON, but it may still contain `{{variables}}`.
    pub variables: Option<Value>,
    pub operation_name: Option<String>,
}

impl BodyDef {
    pub(crate) fn resolve(&self, lookup: &dyn Lookup, missing: &mut Vec<String>) -> BodyDef {
        let mut body = self.clone();
        // Only the selected mode is sent, so only its missing variables are reported.
        let sent = |mode: BodyMode| !self.disabled && self.mode.as_ref() == Some(&mode);
        let mut ignored = vec![];
        let mut resolve = |mode: BodyMode, fill: &mut dyn FnMut(&mut Vec<String>)| {
            fill(if sent(mode) { missing } else { &mut ignored });
        };
        resolve(BodyMode::Raw, &mut |missing| {
            body.raw = self
                .raw
                .as_ref()
                .map(|text| substitute(text, lookup, missing));
        });
        resolve(BodyMode::UrlEncoded, &mut |missing| {
            body.urlencoded = self
                .urlencoded
                .iter()
                .map(|p| p.resolve(lookup, missing))
                .collect();
        });
        resolve(BodyMode::FormData, &mut |missing| {
            body.formdata = self
                .formdata
                .iter()
                .map(|p| p.resolve(lookup, missing))
                .collect();
        });
        resolve(BodyMode::File, &mut |missing| {
            body.file = self.file.as_ref().map(|file| match file {
                FileSource::Path(path) => FileSource::Path(substitute(path, lookup, missing)),
                FileSource::Content(text) => FileSource::Content(substitute(text, lookup, missing)),
            });
        });
        resolve(BodyMode::GraphQl, &mut |missing| {
            body.graphql = self.graphql.as_ref().map(|graphql| GraphQl {
                query: substitute(&graphql.query, lookup, missing),
                variables: graphql
                    .variables
                    .as_ref()
                    .map(|value| substitute_value(value, lookup, missing)),
                operation_name: graphql
                    .operation_name
                    .as_ref()
                    .map(|name| substitute(name, lookup, missing)),
            });
        });
        body
    }
}
