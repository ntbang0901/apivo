//! Sources that reveal a value is secret.

use std::{
    borrow::Cow,
    hash::{DefaultHasher, Hash, Hasher},
};

use apivo_core::{Auth, Headers, Hop, Part, Scopes, Variable, charset, value_to_text};
use apivo_model::{Collection, FormContent, Node, RequestDef};
use apivo_script::decode_text;
use base64::{Engine, prelude::BASE64_STANDARD};
use serde_json::Value;

use super::{
    Redactor, SHORTEST,
    fields::{self, looks_random, scheme_length},
    known::Trust,
    names,
};
use crate::variables;

/// A body with more sensitive fields than this is a list of data. Remembering all would cost memory and
/// slow every later masking.
const MOST_FROM_ONE_TEXT: usize = 10_000;

/// No key is longer than this. Usually it is an image or file in a field named `signature`.
const LONGEST_SECRET: usize = 256 * 1024;

impl Redactor {
    /// Remembers the values of secret variables.
    ///
    /// Ordinary variables count too when their name shows they are secret, since few users change the type.
    pub fn learn(&mut self, scopes: &Scopes) {
        for variable in all(scopes) {
            self.learn_variable(variable);
        }
    }

    pub fn learn_variable(&mut self, variable: &Variable) {
        if variable.value.is_null() {
            return;
        }
        let value = variables::text(&variable.value);
        let declared = variable.kind.as_deref() == Some("secret");
        let is_named = self.is_secret(&variable.key);
        let holds_parts = variable.value.is_array() || opens_container(&value);
        if holds_parts {
            let mut hasher = DefaultHasher::new();
            (&variable.key, &value, declared).hash(&mut hasher);
            let is_new = self.read.insert(hasher.finish());
            if let Some(parts) = is_new.then(|| as_container(&variable.value)).flatten() {
                self.learn_parts(&parts, declared, is_named);
            }
        }
        if declared {
            self.hide(&value);
        } else if is_named && is_hard_to_guess(&value)
            || self.logins.contains(&variable.key) && is_key_like(&value)
            || fields::has_key_prefix(&value)
        {
            let trust = if holds_parts {
                Trust::WholeOnly
            } else {
                Trust::Guess
            };
            self.known.add(&value, trust);
        } else if value.contains("://") {
            self.learn_text(&value);
        }
    }

    /// Remembers secrets inside an object or array at any depth. Scripts often pull one field out to use,
    /// so remembering the object as one string is not enough.
    ///
    /// `declared`: the user said the whole object is secret. `is_named`: it sits in a sensitively named field.
    pub(super) fn learn_parts(&mut self, value: &Value, declared: bool, is_named: bool) {
        match value {
            Value::Array(items) => {
                for item in items {
                    self.learn_parts(item, declared, is_named);
                }
            }
            Value::Object(fields) => {
                let is_named = self.named_parts(fields, is_named);
                for (value, is_named) in fields.values().zip(is_named) {
                    self.learn_parts(value, declared, is_named);
                }
            }
            // Short numbers such as `expires_in` match too much else.
            Value::String(text) if declared && fields::worth_hiding(text) => self.hide(text),
            Value::String(_) | Value::Number(_) if declared || is_named => {
                self.learn_value(&value_to_text(value), is_hard_to_guess);
            }
            _ => {}
        }
    }

    /// Names of secret variables whose value is too short to mask.
    pub fn too_short(scopes: &Scopes) -> Vec<&str> {
        let short = |variable: &&Variable| {
            let length = variables::text(&variable.value).trim().chars().count();
            variable.kind.as_deref() == Some("secret")
                && !variable.value.is_null()
                && (1..SHORTEST).contains(&length)
        };
        all(scopes).filter(short).map(|v| v.key.as_str()).collect()
    }

    /// Remembers what the collection writes directly into auth, and the variables named there.
    pub fn learn_collection(&mut self, collection: &Collection) {
        collection
            .auth
            .iter()
            .for_each(|auth| self.learn_auth(auth));
        let mut nodes: Vec<&Node> = collection.nodes.iter().collect();
        while let Some(node) = nodes.pop() {
            match node {
                Node::Folder(folder) => {
                    folder.auth.iter().for_each(|auth| self.learn_auth(auth));
                    nodes.extend(&folder.nodes);
                }
                Node::Item(item) => self.learn_request(&item.request),
            }
        }
    }

    pub(crate) fn learn_request(&mut self, request: &RequestDef) {
        request.auth.iter().for_each(|auth| self.learn_auth(auth));
        for header in &request.headers {
            self.learn_field(&header.key, header.value.as_deref().unwrap_or_default());
        }
        self.learn_text(&request.url.text());
        let Some(body) = &request.body else { return };
        for field in &body.urlencoded {
            self.learn_field(&field.key, field.value.as_deref().unwrap_or_default());
        }
        for part in &body.formdata {
            if let FormContent::Text(value) = &part.content {
                self.learn_field(&part.key, value);
            }
        }
        if let Some(text) = &body.raw {
            self.learn_text(text);
        }
        let graphql = body.graphql.as_ref();
        if let Some(variables) = graphql.and_then(|graphql| graphql.variables.as_ref()) {
            self.learn_text(&value_to_text(variables));
        }
    }

    /// Remembers credentials, before or after substitution.
    ///
    /// The field name it adds to the request is remembered too, since the user chooses it freely.
    pub fn learn_auth(&mut self, auth: &Auth) {
        let placed_at = match auth.kind.as_str() {
            "apikey" => auth.text("key"),
            "jwt" => auth.text("queryParamKey"),
            _ => None,
        };
        let placed_at = placed_at.filter(|name| !name.is_empty());
        if placed_at.is_some_and(|name| self.names.insert(name.to_lowercase())) {
            // A JSON variable already read may have a field with the name just learnt.
            self.read.clear();
        }
        for (name, value) in &auth.params {
            let is_secret = match auth.kind.as_str() {
                "apikey" => name == "value",
                _ => names::is_key(name),
            };
            if is_secret {
                let value = value_to_text(value);
                self.learn_value(&value, is_key_like);
            }
        }
        if auth.kind == "basic" {
            let [user, password] = ["username", "password"].map(|name| auth.text(name));
            let login = [user.unwrap_or_default(), password.unwrap_or_default()].join(":");
            if login.len() > 1 && !login.contains("{{") {
                self.hide(&BASE64_STANDARD.encode(login));
            }
        }
    }

    /// Remembers what was just sent and received in sensitively named places, so it stays masked when the
    /// server or a script repeats it elsewhere. `false` when there was too much to remember all.
    pub fn learn_hop(&mut self, hop: &Hop) -> bool {
        self.learn_headers(&hop.request.headers);
        self.learn_text(&hop.request.url.to_string());
        let mut all = true;
        for part in hop.request.body.parts() {
            if let Part::Bytes(bytes) = part {
                all &= self.learn_bytes(bytes, &hop.request.headers);
            }
        }
        if let Some(response) = &hop.response {
            self.learn_headers(&response.headers);
            all &= self.learn_bytes(&response.body, &response.headers);
        }
        all
    }

    fn learn_headers(&mut self, headers: &Headers) {
        for header in headers.iter() {
            let name = header.name.to_ascii_lowercase();
            match name.as_str() {
                "cookie" => header
                    .value
                    .split(';')
                    .for_each(|cookie| self.learn_cookie(cookie)),
                "set-cookie" => {
                    self.learn_cookie(header.value.split(';').next().unwrap_or_default());
                }
                _ => self.learn_field(&header.name, &header.value),
            }
        }
    }

    fn learn_cookie(&mut self, cookie: &str) {
        if let Some((_, value)) = cookie.split_once('=') {
            self.learn_value(value.trim(), looks_random);
        }
    }

    fn learn_field(&mut self, name: &str, value: &str) {
        if self.is_secret(name) {
            let value = &value[scheme_length(value)..];
            self.learn_value(value, is_hard_to_guess);
        } else {
            self.learn_text(value);
        }
    }

    /// Reads as a script would: with the stated charset, skipping what is broken.
    fn learn_bytes(&mut self, body: &[u8], headers: &Headers) -> bool {
        let charset = headers.get("Content-Type").and_then(charset);
        self.learn_text(&decode_text(body, charset.unwrap_or_default()))
    }

    /// `false` when there was too much to remember all.
    fn learn_text(&mut self, text: &str) -> bool {
        let is_secret = |name: &str| self.is_secret(name);
        let mut spots = fields::in_text(text, &is_secret);
        spots.extend(fields::in_form(text, &is_secret));
        spots.extend(fields::in_multipart(text, &is_secret));
        let all = spots.len() <= MOST_FROM_ONE_TEXT;
        for (range, _) in spots.into_iter().take(MOST_FROM_ONE_TEXT) {
            self.learn_value(&text[range], is_hard_to_guess);
        }
        all
    }

    fn learn_value(&mut self, value: &str, is_secret: fn(&str) -> bool) {
        if value.contains("{{") {
            let variables = value.split("{{").skip(1);
            let names = variables.filter_map(|rest| Some(rest.split_once("}}")?.0.to_owned()));
            self.logins.extend(names);
        } else if value.len() <= LONGEST_SECRET && fields::worth_hiding(value) && is_secret(value) {
            self.known.add(value, Trust::Guess);
        }
    }
}

/// An object or array, also when written as a JSON string.
fn as_container(value: &Value) -> Option<Cow<'_, Value>> {
    match value {
        Value::Array(_) | Value::Object(_) => Some(Cow::Borrowed(value)),
        Value::String(text) => container(text).map(Cow::Owned),
        _ => None,
    }
}

fn opens_container(text: &str) -> bool {
    text.trim_start().starts_with(['{', '['])
}

pub(super) fn container(text: &str) -> Option<Value> {
    let value = opens_container(text).then(|| serde_json::from_str(text).ok())?;
    value.filter(|value: &Value| value.is_object() || value.is_array())
}

fn all(scopes: &Scopes) -> impl Iterator<Item = &Variable> {
    let scopes = [
        &scopes.local,
        &scopes.data,
        &scopes.environment,
        &scopes.collection,
        &scopes.globals,
    ];
    scopes.into_iter().flat_map(|scope| &scope.values)
}

/// A common-word password is not masked everywhere, since that word appears in many other places.
fn is_hard_to_guess(value: &str) -> bool {
    let length = value.chars().count();
    let has_digit = value.contains(|c: char| c.is_ascii_digit());
    let mixes_case =
        value.chars().skip(1).any(char::is_uppercase) && value.contains(|c: char| c.is_lowercase());
    length >= 8 && (has_digit || mixes_case) || length >= 16
}

/// For values certainly used to sign in.
fn is_key_like(value: &str) -> bool {
    let has_digit = value.contains(|c: char| c.is_ascii_digit());
    is_hard_to_guess(value) || has_digit && value.chars().count() >= SHORTEST
}
