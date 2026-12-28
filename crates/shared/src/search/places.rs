//! Each kind of item declares its own searchable places. To add a kind, write `Searchable` for it
//! and add one line to `parts_of`.

use std::{borrow::Cow, fmt::Write};

use s1post_store::{
    AuthDoc, BodyDoc, BodyKind, CheckDoc, CollectionDoc, DatasetDoc, Doc, EnvironmentDoc,
    ExampleDoc, Field, FolderDoc, GrpcDoc, HeaderPreset, MockDoc, PartKind, ProxyChoice,
    RequestDoc, Scripts, SendSettings, VariableDoc, WebSocketDoc,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::auth;

/// Kind of place, which is also what the user filters by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "SearchPlace")]
pub enum Place {
    Name,
    Address,
    Params,
    Headers,
    Body,
    Scripts,
    Docs,
    Tags,
    Examples,
    Auth,
    Variables,
    Checks,
}

/// The path to a field in the document, written out as a JSON pointer.
#[derive(Clone, Copy)]
pub struct At<'a> {
    parent: Option<&'a At<'a>>,
    key: Key<'a>,
}

#[derive(Clone, Copy)]
enum Key<'a> {
    Name(&'a str),
    Index(usize),
}

const ROOT: At<'static> = At {
    parent: None,
    key: Key::Name(""),
};

impl<'a> At<'a> {
    fn key(&'a self, name: &'a str) -> Self {
        self.child(Key::Name(name))
    }

    fn index(&'a self, index: usize) -> Self {
        self.child(Key::Index(index))
    }

    fn child(&'a self, key: Key<'a>) -> Self {
        Self {
            parent: Some(self),
            key,
        }
    }

    /// Name of the outermost field, for example `headers` for a field in the header table.
    pub fn field(&self) -> &str {
        match (self.parent, self.key) {
            (Some(At { parent: None, .. }), Key::Name(name)) => name,
            (Some(parent), _) => parent.field(),
            (None, _) => "",
        }
    }

    pub fn pointer(&self) -> String {
        let Some(parent) = self.parent else {
            return String::new();
        };
        let mut pointer = parent.pointer();
        // Writing into a String never fails.
        let _ = match self.key {
            Key::Name(name) => write!(pointer, "/{}", name.replace('~', "~0").replace('/', "~1")),
            Key::Index(index) => write!(pointer, "/{index}"),
        };
        pointer
    }
}

/// One piece of text found.
pub struct Piece<'a> {
    pub place: Place,
    pub at: At<'a>,
    /// Names of what holds this text: the example or saved body, then the table row. Empty means
    /// none.
    pub names: [&'a str; 2],
    pub text: Cow<'a, str>,
    /// Only report that it matches, never print it.
    pub secret: bool,
}

pub type Visit<'v> = &'v mut dyn FnMut(Piece<'_>);

pub trait Searchable {
    fn visit(&self, visit: Visit<'_>);
}

pub fn parts_of(doc: &Doc) -> &dyn Searchable {
    match doc {
        Doc::Collection(doc) => doc,
        Doc::Folder(doc) => doc,
        Doc::Request(doc) => doc.as_ref(),
        Doc::Environment(doc) => doc,
        Doc::Dataset(doc) => doc.as_ref(),
        Doc::WebSocket(doc) => doc.as_ref(),
        Doc::Grpc(doc) => doc.as_ref(),
        Doc::Mock(doc) => doc.as_ref(),
    }
}

/// Walks the fields of one kind of place.
struct Walk<'a, 'v> {
    place: Place,
    /// The example or saved body being walked.
    owner: &'a str,
    visit: Visit<'v>,
}

impl Walk<'_, '_> {
    fn text(&mut self, at: At<'_>, text: &str) {
        self.named(at, "", text);
    }

    fn named(&mut self, at: At<'_>, name: &str, text: &str) {
        self.give(at, name, Cow::Borrowed(text), false);
    }

    fn give(&mut self, at: At<'_>, name: &str, text: Cow<'_, str>, secret: bool) {
        if !text.is_empty() {
            (self.visit)(Piece {
                place: self.place,
                at,
                names: [self.owner, name],
                text,
                secret,
            });
        }
    }

    fn fields(&mut self, at: At<'_>, fields: &[Field]) {
        for (index, field) in fields.iter().enumerate() {
            let at = at.index(index);
            self.named(at.key("name"), &field.name, &field.name);
            let value = field.value.as_deref().unwrap_or_default();
            self.named(at.key("value"), &field.name, value);
            self.named(at.key("description"), &field.name, &field.description);
        }
    }

    /// Only the fields of the selected body type. The others keep old text but are not shown.
    fn body(&mut self, at: At<'_>, body: &BodyDoc) {
        match body.kind {
            BodyKind::None => {}
            BodyKind::Json
            | BodyKind::Xml
            | BodyKind::Html
            | BodyKind::JavaScript
            | BodyKind::Text => self.text(at.key("text"), &body.text),
            BodyKind::Form => self.fields(at.key("form"), &body.form),
            BodyKind::File => self.text(at.key("file"), &body.file),
            BodyKind::GraphQl => {
                self.text(at.key("query"), &body.query);
                self.text(at.key("variables"), &body.variables);
                self.text(at.key("operationName"), &body.operation_name);
            }
            BodyKind::Multipart => {
                let parts = at.key("parts");
                for (index, part) in body.parts.iter().enumerate() {
                    let at = parts.index(index);
                    self.named(at.key("name"), &part.name, &part.name);
                    self.named(at.key("description"), &part.name, &part.description);
                    self.named(at.key("contentType"), &part.name, &part.content_type);
                    // Switching between text and file leaves the other part in the file without
                    // showing it.
                    if part.kind == PartKind::Text {
                        self.named(at.key("value"), &part.name, &part.value);
                        continue;
                    }
                    self.named(at.key("fileName"), &part.name, &part.file_name);
                    let files = at.key("files");
                    for (index, file) in part.files.iter().enumerate() {
                        self.named(files.index(index), &part.name, file);
                    }
                }
            }
        }
    }

    fn proxy(&mut self, settings: &SendSettings) {
        let Some(ProxyChoice::Custom {
            url,
            username,
            password,
        }) = &settings.proxy
        else {
            return;
        };
        let parent = ROOT.key("settings");
        let at = parent.key("proxy");
        // An address with `@` may carry a password typed into it.
        self.give(at.key("url"), "", Cow::Borrowed(url), url.contains('@'));
        self.text(at.key("username"), username.as_deref().unwrap_or_default());
        let password = password.as_deref().unwrap_or_default();
        let is_secret = !is_template(password);
        self.give(at.key("password"), "", Cow::Borrowed(password), is_secret);
    }

    fn scripts(&mut self, scripts: &Scripts) {
        let at = ROOT.key("scripts");
        self.text(at.key("beforeRequest"), &scripts.before_request);
        self.text(at.key("afterResponse"), &scripts.after_response);
    }

    fn checks(&mut self, checks: &[CheckDoc]) {
        let at = ROOT.key("checks");
        for (index, row) in checks.iter().enumerate() {
            let at = at.index(index);
            self.named(at.key("name"), &row.path, &row.name);
            self.named(at.key("path"), &row.path, &row.path);
            if let Some(value) = &row.value {
                self.give(at.key("value"), &row.path, value_text(value), false);
            }
        }
    }

    fn auth(&mut self, auth: Option<&AuthDoc>) {
        let Some(auth) = auth.filter(|auth| auth.kind != "none") else {
            return;
        };
        let at = ROOT.key("auth");
        for (name, value) in &auth.params {
            if !auth::is_typed(&auth.kind, name) {
                continue;
            }
            if let Some(rows) = value.as_array().filter(|_| auth::is_table(name)) {
                self.extra_params(at.key(name), rows);
            } else {
                self.param(at.key(name), name, value, auth::is_secret(name));
            }
        }
    }

    /// Extra parameters for fetching a token. The user names them, so each row is checked for
    /// whether to mask it.
    fn extra_params(&mut self, at: At<'_>, rows: &[Value]) {
        for (index, row) in rows.iter().enumerate() {
            let at = at.index(index);
            let name = row.get("key").map(value_text).unwrap_or_default();
            self.named(at.key("key"), &name, &name);
            if let Some(value) = row.get("value") {
                self.param(at.key("value"), &name, value, auth::is_secret(&name));
            }
        }
    }

    fn param(&mut self, at: At<'_>, name: &str, value: &Value, secret: bool) {
        match value {
            Value::Array(items) => {
                for (index, item) in items.iter().enumerate() {
                    self.param(at.index(index), name, item, secret);
                }
            }
            Value::Object(items) => {
                for (key, item) in items {
                    self.param(at.key(key), name, item, secret);
                }
            }
            Value::Null | Value::Bool(_) => {}
            value => {
                let text = value_text(value);
                let secret = secret && !is_template(&text);
                self.give(at, name, text, secret);
            }
        }
    }

    fn variables(&mut self, variables: &[VariableDoc]) {
        let at = ROOT.key("variables");
        for (index, variable) in variables.iter().enumerate() {
            let at = at.index(index);
            self.named(at.key("name"), &variable.name, &variable.name);
            // The value of a secret variable is not here, but a draft may still have it.
            if let (Some(value), false) = (&variable.value, variable.secret) {
                self.give(at.key("value"), &variable.name, value_text(value), false);
            }
            let description = &variable.description;
            self.named(at.key("description"), &variable.name, description);
        }
    }
}

/// The value as text, as the user sees it in the input.
pub fn value_text(value: &Value) -> Cow<'_, str> {
    match value {
        Value::Null => Cow::Borrowed(""),
        Value::String(text) => Cow::Borrowed(text),
        value => Cow::Owned(value.to_string()),
    }
}

/// Made of `{{variable}}` only, so showing it reveals nothing.
fn is_template(text: &str) -> bool {
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("{{") {
        let Some((_, after)) = after.split_once("}}") else {
            return false;
        };
        if !before.trim().is_empty() {
            return false;
        }
        rest = after;
    }
    rest.trim().is_empty()
}

fn at<'a, 'v>(place: Place, visit: Visit<'v>) -> Walk<'a, 'v> {
    Walk {
        place,
        owner: "",
        visit,
    }
}

fn tags(tags: &[String], visit: Visit<'_>) {
    let list = ROOT.key("tags");
    for (index, tag) in tags.iter().enumerate() {
        at(Place::Tags, visit).text(list.index(index), tag);
    }
}

impl Searchable for HeaderPreset {
    fn visit(&self, visit: Visit<'_>) {
        at(Place::Name, visit).text(ROOT.key("name"), &self.name);
        at(Place::Headers, visit).fields(ROOT.key("headers"), &self.headers);
    }
}

impl Searchable for CollectionDoc {
    fn visit(&self, visit: Visit<'_>) {
        at(Place::Name, visit).text(ROOT.key("name"), &self.name);
        tags(&self.tags, visit);
        at(Place::Docs, visit).text(ROOT.key("description"), &self.description);
        at(Place::Headers, visit).fields(ROOT.key("headers"), &self.headers);
        at(Place::Auth, visit).auth(self.auth.as_ref());
        at(Place::Variables, visit).variables(&self.variables);
        at(Place::Address, visit).proxy(&self.settings);
        at(Place::Scripts, visit).scripts(&self.scripts);
        at(Place::Checks, visit).checks(&self.checks);
    }
}

impl Searchable for MockDoc {
    fn visit(&self, visit: Visit<'_>) {
        at(Place::Name, visit).text(ROOT.key("name"), &self.name);
        at(Place::Docs, visit).text(ROOT.key("description"), &self.description);
        let scenarios = ROOT.key("scenarios");
        for (index, scenario) in self.scenarios.iter().enumerate() {
            if let Some(code) = &scenario.code {
                let place = scenarios.index(index);
                let mut walk = Walk {
                    owner: &scenario.name,
                    ..at(Place::Scripts, visit)
                };
                walk.text(place.key("code"), code);
            }
        }
        let helpers = ROOT.key("helpers");
        for (index, helper) in self.helpers.iter().flatten().enumerate() {
            let place = helpers.index(index);
            let mut walk = Walk {
                owner: &helper.name,
                ..at(Place::Scripts, visit)
            };
            walk.text(place.key("code"), &helper.code);
        }
    }
}

impl Searchable for FolderDoc {
    fn visit(&self, visit: Visit<'_>) {
        at(Place::Name, visit).text(ROOT.key("name"), &self.name);
        tags(&self.tags, visit);
        at(Place::Docs, visit).text(ROOT.key("description"), &self.description);
        at(Place::Headers, visit).fields(ROOT.key("headers"), &self.headers);
        at(Place::Auth, visit).auth(self.auth.as_ref());
        at(Place::Address, visit).proxy(&self.settings);
        at(Place::Scripts, visit).scripts(&self.scripts);
        at(Place::Checks, visit).checks(&self.checks);
    }
}

impl Searchable for DatasetDoc {
    fn visit(&self, visit: Visit<'_>) {
        at(Place::Name, visit).text(ROOT.key("name"), &self.name);
        at(Place::Docs, visit).text(ROOT.key("description"), &self.description);
        let views = ROOT.key("views");
        for (index, view) in self.views.iter().enumerate() {
            let one = views.index(index);
            at(Place::Name, visit).text(one.key("name"), &view.name);
            at(Place::Docs, visit).text(one.key("description"), &view.description);
            at(Place::Body, visit).named(one.key("query"), &view.name, &view.query);
        }
    }
}

impl Searchable for RequestDoc {
    fn visit(&self, visit: Visit<'_>) {
        at(Place::Name, visit).text(ROOT.key("name"), &self.name);
        at(Place::Address, visit).text(ROOT.key("url"), &self.url);
        tags(&self.tags, visit);
        at(Place::Params, visit).fields(ROOT.key("params"), &self.params);
        at(Place::Params, visit).fields(ROOT.key("pathParams"), &self.path_params);
        at(Place::Auth, visit).auth(self.auth.as_ref());
        at(Place::Headers, visit).fields(ROOT.key("headers"), &self.headers);
        at(Place::Body, visit).body(ROOT.key("body"), &self.body);
        let bodies = ROOT.key("savedBodies");
        for (index, saved) in self.saved_bodies.iter().enumerate() {
            let place = bodies.index(index);
            let mut walk = Walk {
                owner: &saved.name,
                ..at(Place::Body, visit)
            };
            walk.text(place.key("name"), &saved.name);
            walk.body(place.key("body"), &saved.body);
        }
        at(Place::Address, visit).proxy(&self.settings);
        at(Place::Scripts, visit).scripts(&self.scripts);
        at(Place::Checks, visit).checks(&self.checks);
        at(Place::Docs, visit).text(ROOT.key("description"), &self.description);
        let examples = ROOT.key("examples");
        for (index, saved) in self.examples.iter().enumerate() {
            example(examples.index(index), saved, visit);
        }
    }
}

fn example(place: At<'_>, example: &ExampleDoc, visit: Visit<'_>) {
    let mut walk = Walk {
        owner: &example.name,
        ..at(Place::Examples, visit)
    };
    walk.text(place.key("name"), &example.name);
    if let Some(request) = &example.request {
        let place = place.key("request");
        walk.text(place.key("url"), &request.url);
        walk.fields(place.key("params"), &request.params);
        walk.fields(place.key("pathParams"), &request.path_params);
        walk.fields(place.key("headers"), &request.headers);
        walk.body(place.key("body"), &request.body);
    }
    let place = place.key("response");
    walk.text(place.key("reason"), &example.response.reason);
    walk.fields(place.key("headers"), &example.response.headers);
    if !example.response.base64 {
        walk.text(place.key("body"), &example.response.body);
    }
}

impl Searchable for WebSocketDoc {
    fn visit(&self, visit: Visit<'_>) {
        at(Place::Name, visit).text(ROOT.key("name"), &self.name);
        at(Place::Address, visit).text(ROOT.key("url"), &self.url);
        tags(&self.tags, visit);
        at(Place::Params, visit).fields(ROOT.key("params"), &self.params);
        at(Place::Params, visit).fields(ROOT.key("pathParams"), &self.path_params);
        at(Place::Auth, visit).auth(self.auth.as_ref());
        at(Place::Headers, visit).fields(ROOT.key("headers"), &self.headers);
        let message = ROOT.key("message");
        at(Place::Body, visit).text(message.key("text"), &self.message.text);
        let messages = ROOT.key("messages");
        for (index, saved) in self.messages.iter().enumerate() {
            let place = messages.index(index);
            let mut walk = Walk {
                owner: &saved.name,
                ..at(Place::Body, visit)
            };
            walk.text(place.key("name"), &saved.name);
            walk.text(place.key("text"), &saved.text);
        }
        at(Place::Docs, visit).text(ROOT.key("description"), &self.description);
    }
}

impl Searchable for GrpcDoc {
    fn visit(&self, visit: Visit<'_>) {
        at(Place::Name, visit).text(ROOT.key("name"), &self.name);
        at(Place::Address, visit).text(ROOT.key("url"), &self.url);
        at(Place::Address, visit).text(ROOT.key("method"), &self.method);
        tags(&self.tags, visit);
        at(Place::Auth, visit).auth(self.auth.as_ref());
        at(Place::Headers, visit).fields(ROOT.key("metadata"), &self.metadata);
        let messages = ROOT.key("messages");
        for (index, message) in self.messages.iter().enumerate() {
            let place = messages.index(index);
            let mut walk = Walk {
                owner: &message.name,
                ..at(Place::Body, visit)
            };
            walk.text(place.key("name"), &message.name);
            walk.text(place.key("text"), &message.text);
        }
        at(Place::Docs, visit).text(ROOT.key("description"), &self.description);
    }
}

impl Searchable for EnvironmentDoc {
    fn visit(&self, visit: Visit<'_>) {
        at(Place::Name, visit).text(ROOT.key("name"), &self.name);
        at(Place::Docs, visit).text(ROOT.key("description"), &self.description);
        at(Place::Variables, visit).variables(&self.variables);
    }
}
