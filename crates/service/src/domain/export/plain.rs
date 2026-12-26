//! Mật khẩu và token viết thẳng trong phần tử: chúng nằm sẵn trong file nên sẽ đi theo. Chỉ nêu chỗ,
//! không bao giờ trả giá trị ra.

use std::collections::HashSet;

use s1post_exchange::{looks_secret, write::Writer};
use s1post_runner::Redactor;
use s1post_store::{AuthDoc, BodyDoc, Doc, ExampleDoc, Field, RequestDoc, Scripts, VariableDoc};
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use super::gather::Gathered;
use crate::domain::history::hide::{each_secret, is_template};

#[derive(Debug, Serialize, TS)]
pub(crate) struct PlainSecret {
    item: String,
    /// Đường đi tới phần tử.
    name: String,
    /// JSON pointer của ô trong phần tử.
    pointer: String,
    part: PlainPart,
    /// Tên của header, tham số, biến hay ví dụ; trống khi loại ô đã đủ nói.
    field: String,
}

#[derive(Clone, Copy, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
enum PlainPart {
    Header,
    Param,
    Auth,
    Url,
    Body,
    FormField,
    ScriptBefore,
    ScriptAfter,
    Example,
    Variable,
}

pub(super) fn find(gathered: &Gathered, known: &Redactor, writer: &dyn Writer) -> Vec<PlainSecret> {
    let export = &gathered.export;
    let mut finder = Finder {
        gathered,
        known,
        seen: HashSet::new(),
        found: vec![],
        item: String::new(),
    };
    for tree in &export.collections {
        tree.visit(&mut |one| {
            finder.item = gathered.original(&one.id).to_owned();
            let before = finder.found.len();
            finder.doc(&one.doc);
            let found = finder.found.split_off(before).into_iter();
            let kept = found.filter(|secret| writer.holds(&one.doc, &secret.pointer));
            finder.found.extend(kept);
        });
    }
    for environment in &export.environments {
        finder.item = environment.id.clone();
        finder.variables(&environment.doc.variables);
    }
    if let Some(globals) = &export.globals {
        finder.item = s1post_store::GLOBALS.into();
        finder.variables(&globals.variables);
    }
    finder.found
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
            });
        }
    }

    fn doc(&mut self, doc: &Doc) {
        match doc {
            Doc::Collection(doc) => {
                self.auth(doc.auth.as_ref());
                self.fields("/headers", PlainPart::Header, &doc.headers);
                self.variables(&doc.variables);
                self.scripts(&doc.scripts);
            }
            Doc::Folder(doc) => {
                self.auth(doc.auth.as_ref());
                self.fields("/headers", PlainPart::Header, &doc.headers);
                self.scripts(&doc.scripts);
            }
            Doc::Request(doc) => self.request(doc),
            Doc::Environment(_) => {}
        }
    }

    fn request(&mut self, doc: &RequestDoc) {
        self.fields("/headers", PlainPart::Header, &doc.headers);
        self.auth(doc.auth.as_ref());
        self.url("/url".into(), &doc.url, PlainPart::Url, "");
        self.fields("/params", PlainPart::Param, &doc.params);
        self.fields("/pathParams", PlainPart::Param, &doc.path_params);
        self.body("/body", &doc.body);
        self.scripts(&doc.scripts);
        for (index, example) in doc.examples.iter().enumerate() {
            self.example(&format!("/examples/{index}"), example);
        }
    }

    /// Mọi chỗ trong một ví dụ đều được gọi theo tên ví dụ.
    fn example(&mut self, at: &str, example: &ExampleDoc) {
        let (part, name) = (PlainPart::Example, example.name.as_str());
        if let Some(request) = &example.request {
            self.url(format!("{at}/request/url"), &request.url, part, name);
            for (index, field) in request.headers.iter().enumerate() {
                if self.is_hidden(field) {
                    let pointer = format!("{at}/request/headers/{index}/value");
                    self.tell(pointer, part, name);
                }
            }
            if self.known.body(&request.body.text) != request.body.text {
                self.tell(format!("{at}/request/body/text"), part, name);
            }
        }
        for (index, field) in example.response.headers.iter().enumerate() {
            if self.is_hidden(field) {
                let pointer = format!("{at}/response/headers/{index}/value");
                self.tell(pointer, part, name);
            }
        }
        let body = &example.response.body;
        if !example.response.base64 && self.known.body(body) != *body {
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

    fn fields(&mut self, at: &str, part: PlainPart, fields: &[Field]) {
        for (index, field) in fields.iter().enumerate() {
            if self.is_hidden(field) {
                self.tell(format!("{at}/{index}/value"), part, &field.name);
            }
        }
    }

    fn auth(&mut self, auth: Option<&AuthDoc>) {
        let Some(auth) = auth else {
            return;
        };
        for (name, value) in &auth.params {
            let mut has_typed = false;
            each_secret(&auth.kind, name, value, &mut |text| {
                has_typed |= !text.is_empty();
            });
            let known = matches!(value, Value::String(text) if self.known.text(text) != *text);
            if has_typed || known {
                let pointer = format!("/auth/{}", escape(name));
                self.tell(pointer, PlainPart::Auth, name);
            }
        }
    }

    fn body(&mut self, at: &str, body: &BodyDoc) {
        for (part, text) in [("text", &body.text), ("variables", &body.variables)] {
            if self.known.body(text) != *text {
                self.tell(format!("{at}/{part}"), PlainPart::Body, "");
            }
        }
        self.fields(&format!("{at}/form"), PlainPart::FormField, &body.form);
        for (index, part) in body.parts.iter().enumerate() {
            if self.known.field(&part.name, &part.value) != part.value {
                let pointer = format!("{at}/parts/{index}/value");
                self.tell(pointer, PlainPart::FormField, &part.name);
            }
        }
    }

    /// Mã nguồn chỉ dò giá trị đã biết, vì `token = layToken()` không phải là bí mật.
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

    /// Biến không đánh dấu bí mật mà tên hay giá trị cho thấy là bí mật.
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
