//! Passwords and tokens typed directly into items: they are already in the files, so they go along.
//! Only the places are named; values are never returned.

use std::collections::HashSet;

use s1post_exchange::{looks_secret, write::Writer};
use s1post_runner::Redactor;
use s1post_store::{
    AuthDoc, BodyDoc, CheckDoc, Doc, EnvironmentDoc, ExampleDoc, Field, GrpcDoc, RequestDoc,
    Scripts, VariableDoc, WebSocketDoc,
};
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use super::Gathered;
use crate::{
    Error,
    scan::{Judge, Spot},
    secrets::{each_secret, hidden_expectation, is_template},
};

#[derive(Debug, Serialize, TS)]
pub struct PlainSecret {
    pub item: String,
    /// Path to the item.
    pub name: String,
    /// JSON pointer of the field in the item.
    pub pointer: String,
    pub part: PlainPart,
    /// Name of the header, parameter, variable, example or saved body; empty when the kind of field
    /// says enough.
    pub field: String,
    /// Where the secret starts in the field, so it can be moved with `scan.move`. Absent when it is
    /// only recognized by the field name.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub from: Option<u32>,
}

impl PlainSecret {
    /// A place the scanner found in the item `item`, reached by `name`.
    pub fn at(item: &str, name: &str, spot: &Spot) -> Self {
        Self {
            item: item.to_owned(),
            name: name.to_owned(),
            pointer: spot.pointer.clone(),
            part: PlainPart::of(&spot.pointer),
            field: spot.field.clone(),
            from: Some(spot.from),
        }
    }

    pub fn is_scanned(&self) -> bool {
        self.from.is_some()
    }
}

#[derive(Clone, Copy, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum PlainPart {
    Header,
    Param,
    Auth,
    Url,
    Body,
    FormField,
    ScriptBefore,
    ScriptAfter,
    /// Expected values in the assertion table.
    Check,
    Example,
    Variable,
    Message,
    Proxy,
    /// Names, descriptions and other free text.
    Text,
}

impl PlainPart {
    fn of(pointer: &str) -> Self {
        let mut parts = pointer.split('/').skip(1);
        match (parts.next().unwrap_or_default(), parts.next()) {
            ("headers", _) => Self::Header,
            ("params" | "pathParams", _) => Self::Param,
            ("auth", _) => Self::Auth,
            ("url", _) => Self::Url,
            ("body", Some("form" | "parts")) => Self::FormField,
            ("body" | "savedBodies", _) => Self::Body,
            ("scripts", Some("beforeRequest")) => Self::ScriptBefore,
            ("scripts", _) => Self::ScriptAfter,
            ("checks", _) => Self::Check,
            ("examples", _) => Self::Example,
            ("variables", _) => Self::Variable,
            ("message" | "messages", _) => Self::Message,
            ("settings", Some("proxy")) => Self::Proxy,
            _ => Self::Text,
        }
    }
}

pub fn plain_secrets(
    gathered: &Gathered,
    judge: &Judge,
    writer: &dyn Writer,
) -> Result<Vec<PlainSecret>, Error> {
    let export = &gathered.export;
    let mut finder = Finder {
        gathered,
        known: &gathered.known,
        seen: HashSet::new(),
        found: vec![],
        item: String::new(),
    };
    let mut failed = None;
    for tree in &export.collections {
        tree.visit(&mut |one| {
            finder.item = gathered.original(&one.id).to_owned();
            let before = finder.found.len();
            finder.doc(&one.doc);
            if let Err(error) = finder.weigh(before, &one.doc, judge) {
                failed = Some(error);
            }
            let found = finder.found.split_off(before).into_iter();
            let kept = found.filter(|secret| writer.holds(&one.doc, &secret.pointer));
            finder.found.extend(kept);
        });
    }
    if let Some(error) = failed {
        return Err(error);
    }
    for environment in &export.environments {
        finder.item = environment.id.clone();
        let before = finder.found.len();
        finder.variables(&environment.doc.variables);
        let doc = Doc::Environment(environment.doc.clone());
        finder.weigh(before, &doc, judge)?;
    }
    if let Some(globals) = &export.globals {
        finder.item = s1post_store::GLOBALS.into();
        let before = finder.found.len();
        finder.variables(&globals.variables);
        let doc = Doc::Environment(EnvironmentDoc {
            variables: globals.variables.clone(),
            ..EnvironmentDoc::default()
        });
        finder.weigh(before, &doc, judge)?;
    }
    Ok(finder.found)
}

struct Finder<'a> {
    gathered: &'a Gathered,
    known: &'a Redactor,
    seen: HashSet<(String, String)>,
    found: Vec<PlainSecret>,
    item: String,
}

impl Finder<'_> {
    fn tell(&mut self, pointer: String, part: PlainPart, field: &str) {
        if self.seen.insert((self.item.clone(), pointer.clone())) {
            self.found.push(PlainSecret {
                item: self.item.clone(),
                name: self.gathered.path_of(&self.item),
                pointer,
                part,
                field: field.to_owned(),
                from: None,
            });
        }
    }

    /// Merges with the scanner: a dismissed place is no longer reported, a place only the scanner
    /// recognizes is added, and every place gets a position so it can be moved.
    fn weigh(&mut self, before: usize, doc: &Doc, judge: &Judge) -> Result<(), Error> {
        let marks = judge.marks(&self.item, doc)?;
        let mine = self.found.split_off(before).into_iter();
        for mut secret in mine {
            let mut here = marks
                .iter()
                .filter(|mark| mark.pointer == secret.pointer)
                .peekable();
            let is_known = here.peek().is_some();
            secret.from = here.find(|mark| !mark.muted).map(|mark| mark.from);
            if !is_known || secret.from.is_some() {
                self.found.push(secret);
            }
        }
        for mark in marks.into_iter().filter(|mark| !mark.muted) {
            let count = self.found.len();
            let part = PlainPart::of(&mark.pointer);
            self.tell(mark.pointer, part, &mark.field);
            if let Some(added) = self.found.get_mut(count) {
                added.from = Some(mark.from);
            }
        }
        Ok(())
    }

    fn doc(&mut self, doc: &Doc) {
        match doc {
            Doc::Collection(doc) => {
                self.auth(doc.auth.as_ref());
                self.fields("/headers", PlainPart::Header, &doc.headers, None);
                self.variables(&doc.variables);
                self.scripts(&doc.scripts);
                self.checks(&doc.checks);
            }
            Doc::Folder(doc) => {
                self.auth(doc.auth.as_ref());
                self.fields("/headers", PlainPart::Header, &doc.headers, None);
                self.scripts(&doc.scripts);
                self.checks(&doc.checks);
            }
            Doc::Request(doc) => self.request(doc),
            Doc::WebSocket(doc) => self.socket(doc),
            Doc::Grpc(doc) => self.grpc(doc),
            Doc::Environment(_) | Doc::Dataset(_) | Doc::Mock(_) => {}
        }
    }

    fn request(&mut self, doc: &RequestDoc) {
        self.fields("/headers", PlainPart::Header, &doc.headers, None);
        self.auth(doc.auth.as_ref());
        self.url("/url".into(), &doc.url, PlainPart::Url, "");
        self.fields("/params", PlainPart::Param, &doc.params, None);
        self.fields("/pathParams", PlainPart::Param, &doc.path_params, None);
        self.body("/body", &doc.body, None);
        for (index, saved) in doc.saved_bodies.iter().enumerate() {
            let at = format!("/savedBodies/{index}/body");
            self.body(&at, &saved.body, Some((PlainPart::Body, &saved.name)));
        }
        self.scripts(&doc.scripts);
        self.checks(&doc.checks);
        for (index, example) in doc.examples.iter().enumerate() {
            self.example(&format!("/examples/{index}"), example);
        }
    }

    fn socket(&mut self, doc: &WebSocketDoc) {
        self.fields("/headers", PlainPart::Header, &doc.headers, None);
        self.auth(doc.auth.as_ref());
        self.url("/url".into(), &doc.url, PlainPart::Url, "");
        self.fields("/params", PlainPart::Param, &doc.params, None);
        self.fields("/pathParams", PlainPart::Param, &doc.path_params, None);
        let mut message = |pointer: String, text: &str, name: &str| {
            if self.known.body(text) != text {
                self.tell(pointer, PlainPart::Message, name);
            }
        };
        message("/message/text".into(), &doc.message.text, "");
        for (index, saved) in doc.messages.iter().enumerate() {
            message(format!("/messages/{index}/text"), &saved.text, &saved.name);
        }
    }

    fn grpc(&mut self, doc: &GrpcDoc) {
        self.fields("/metadata", PlainPart::Header, &doc.metadata, None);
        self.auth(doc.auth.as_ref());
        self.url("/url".into(), &doc.url, PlainPart::Url, "");
        for (index, message) in doc.messages.iter().enumerate() {
            if self.known.body(&message.text) != message.text {
                let pointer = format!("/messages/{index}/text");
                self.tell(pointer, PlainPart::Message, &message.name);
            }
        }
    }

    /// Every place inside an example goes by the example's name.
    fn example(&mut self, at: &str, example: &ExampleDoc) {
        let (part, name) = (PlainPart::Example, example.name.as_str());
        if let Some(request) = &example.request {
            let at = format!("{at}/request");
            self.url(format!("{at}/url"), &request.url, part, name);
            for (list, fields) in [
                ("params", &request.params),
                ("pathParams", &request.path_params),
                ("headers", &request.headers),
            ] {
                self.fields(&format!("{at}/{list}"), part, fields, Some(name));
            }
            self.body(&format!("{at}/body"), &request.body, Some((part, name)));
        }
        let response = &example.response;
        self.fields(
            &format!("{at}/response/headers"),
            part,
            &response.headers,
            Some(name),
        );
        if !response.base64 && self.known.body(&response.body) != response.body {
            self.tell(format!("{at}/response/body"), part, name);
        }
    }

    fn url(&mut self, pointer: String, url: &str, part: PlainPart, field: &str) {
        if self.known.url(url) != url {
            self.tell(pointer, part, field);
        }
    }

    fn is_hidden(&self, field: &Field) -> bool {
        let value = field.value.as_deref().unwrap_or_default();
        self.known.field(&field.name, value) != value
    }

    /// `owner` is the name of the thing holding these fields, when the field names alone are not
    /// enough to find them.
    fn fields(&mut self, at: &str, part: PlainPart, fields: &[Field], owner: Option<&str>) {
        for (index, field) in fields.iter().enumerate() {
            if self.is_hidden(field) {
                let pointer = format!("{at}/{index}/value");
                self.tell(pointer, part, owner.unwrap_or(&field.name));
            }
        }
    }

    fn auth(&mut self, auth: Option<&AuthDoc>) {
        let Some(auth) = auth else {
            return;
        };
        for (name, value) in &auth.params {
            // The `key` of an API key is the name of a header or parameter, not a secret key.
            let is_label = auth.kind == "apikey" && name == "key";
            let mut has_typed = false;
            if !is_label {
                each_secret(&auth.kind, name, value, &mut |text| {
                    has_typed |= !text.is_empty();
                });
            }
            let known = matches!(value, Value::String(text) if self.known.text(text) != *text);
            if has_typed || known {
                let pointer = format!("/auth/{}", escape(name));
                self.tell(pointer, PlainPart::Auth, name);
            }
        }
    }

    fn body(&mut self, at: &str, body: &BodyDoc, owner: Option<(PlainPart, &str)>) {
        let (text_part, text_name) = owner.unwrap_or((PlainPart::Body, ""));
        let field_part = owner.map_or(PlainPart::FormField, |(part, _)| part);
        let owner = owner.map(|(_, name)| name);
        for (name, content) in [
            ("text", &body.text),
            ("query", &body.query),
            ("variables", &body.variables),
        ] {
            if self.known.body(content) != *content {
                self.tell(format!("{at}/{name}"), text_part, text_name);
            }
        }
        self.fields(&format!("{at}/form"), field_part, &body.form, owner);
        for (index, part) in body.parts.iter().enumerate() {
            if self.known.field(&part.name, &part.value) != part.value {
                let pointer = format!("{at}/parts/{index}/value");
                self.tell(pointer, field_part, owner.unwrap_or(&part.name));
            }
        }
    }

    /// Source code is only checked for known values, because `token = getToken()` is not a secret.
    fn scripts(&mut self, scripts: &Scripts) {
        for (pointer, source, part) in [
            (
                "/scripts/beforeRequest",
                &scripts.before_request,
                PlainPart::ScriptBefore,
            ),
            (
                "/scripts/afterResponse",
                &scripts.after_response,
                PlainPart::ScriptAfter,
            ),
        ] {
            if self.known.known(source) != *source {
                self.tell(pointer.into(), part, "");
            }
        }
    }

    fn checks(&mut self, checks: &[CheckDoc]) {
        for (index, check) in checks.iter().enumerate() {
            let value = check.expected();
            if hidden_expectation(check, self.known).is_some() || self.known.text(&value) != value {
                let pointer = format!("/checks/{index}/value");
                self.tell(pointer, PlainPart::Check, &check.path);
            }
        }
    }

    /// Variables not marked secret whose name or value shows they are one.
    fn variables(&mut self, variables: &[VariableDoc]) {
        for (index, variable) in variables.iter().enumerate() {
            let Some(Value::String(value)) = &variable.value else {
                continue;
            };
            if variable.secret || value.is_empty() || is_template(value) {
                continue;
            }
            if looks_secret(&variable.name, value) || self.known.text(value) != *value {
                let pointer = format!("/variables/{index}/value");
                self.tell(pointer, PlainPart::Variable, &variable.name);
            }
        }
    }
}

fn escape(part: &str) -> String {
    part.replace('~', "~0").replace('/', "~1")
}
