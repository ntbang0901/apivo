//! Mật khẩu và token viết thẳng trong phần tử: chúng nằm sẵn trong file nên sẽ đi theo. Chỉ nêu chỗ,
//! không bao giờ trả giá trị ra.

use std::collections::HashSet;

use s1post_exchange::{looks_secret, write::Writer};
use s1post_runner::Redactor;
use s1post_store::{AuthDoc, BodyDoc, Doc, Field, RequestDoc, Scripts, VariableDoc};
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
    /// Loại ô, ví dụ `header Authorization`.
    what: String,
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
    fn tell(&mut self, pointer: String, what: String) {
        if self.seen.insert((self.item.clone(), pointer.clone())) {
            self.found.push(PlainSecret {
                item: self.item.clone(),
                name: self.gathered.path_of(&self.item),
                pointer,
                what,
            });
        }
    }

    fn doc(&mut self, doc: &Doc) {
        match doc {
            Doc::Collection(doc) => {
                self.auth(doc.auth.as_ref());
                self.fields("/headers", "header", &doc.headers);
                self.variables(&doc.variables);
                self.scripts(&doc.scripts);
            }
            Doc::Folder(doc) => {
                self.auth(doc.auth.as_ref());
                self.fields("/headers", "header", &doc.headers);
                self.scripts(&doc.scripts);
            }
            Doc::Request(doc) => self.request(doc),
            Doc::Environment(_) => {}
        }
    }

    fn request(&mut self, doc: &RequestDoc) {
        self.fields("/headers", "header", &doc.headers);
        self.auth(doc.auth.as_ref());
        self.url("/url".into(), &doc.url, "địa chỉ");
        self.fields("/params", "tham số", &doc.params);
        self.fields("/pathParams", "tham số", &doc.path_params);
        self.body("/body", &doc.body);
        self.scripts(&doc.scripts);
        for (index, example) in doc.examples.iter().enumerate() {
            let what = format!("ví dụ “{}”", example.name);
            let at = format!("/examples/{index}");
            if let Some(request) = &example.request {
                self.url(format!("{at}/request/url"), &request.url, &what);
                self.fields(&format!("{at}/request/headers"), &what, &request.headers);
                if self.known.body(&request.body.text) != request.body.text {
                    self.tell(format!("{at}/request/body/text"), what.clone());
                }
            }
            self.fields(
                &format!("{at}/response/headers"),
                &what,
                &example.response.headers,
            );
            let body = &example.response.body;
            if !example.response.base64 && self.known.body(body) != *body {
                self.tell(format!("{at}/response/body"), what);
            }
        }
    }

    fn url(&mut self, pointer: String, url: &str, what: &str) {
        if self.known.url(url) != url {
            self.tell(pointer, what.into());
        }
    }

    fn fields(&mut self, at: &str, kind: &str, fields: &[Field]) {
        for (index, field) in fields.iter().enumerate() {
            let value = field.value.as_deref().unwrap_or_default();
            if self.known.field(&field.name, value) != value {
                let what = format!("{kind} {}", field.name);
                self.tell(format!("{at}/{index}/value"), what);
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
                self.tell(pointer, format!("xác thực: {name}"));
            }
        }
    }

    fn body(&mut self, at: &str, body: &BodyDoc) {
        for (part, text) in [("text", &body.text), ("variables", &body.variables)] {
            if self.known.body(text) != *text {
                self.tell(format!("{at}/{part}"), "body".into());
            }
        }
        self.fields(&format!("{at}/form"), "ô của form", &body.form);
        for (index, part) in body.parts.iter().enumerate() {
            if self.known.field(&part.name, &part.value) != part.value {
                let what = format!("ô của form {}", part.name);
                self.tell(format!("{at}/parts/{index}/value"), what);
            }
        }
    }

    /// Mã nguồn chỉ dò giá trị đã biết, vì `token = layToken()` không phải là bí mật.
    fn scripts(&mut self, scripts: &Scripts) {
        for (part, source, what) in [
            (
                "beforeRequest",
                &scripts.before_request,
                "script chạy trước",
            ),
            ("afterResponse", &scripts.after_response, "script chạy sau"),
        ] {
            if self.known.known(source) != *source {
                self.tell(format!("/scripts/{part}"), what.into());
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
                let what = format!("biến {}", variable.name);
                self.tell(format!("/variables/{index}/value"), what);
            }
        }
    }
}

fn escape(part: &str) -> String {
    part.replace('~', "~0").replace('/', "~1")
}
