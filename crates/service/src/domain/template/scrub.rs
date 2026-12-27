//! Bỏ bí mật ra khỏi một collection trước khi nó thành mẫu.

use std::collections::BTreeSet;

use s1post_runner::{Redactor, decode_base64};
use s1post_store::{AuthDoc, BodyDoc, Doc, ExampleDoc, Field, RequestDoc, Tree};
use serde_json::{Value, json};

use super::Branch;

const MASK: &str = "****";

pub(super) struct Scrub {
    redactor: Redactor,
    known: Redactor,
    blanked: BTreeSet<String>,
}

impl Scrub {
    pub fn new(secrets: Vec<String>) -> Self {
        let mut known = Redactor::new();
        secrets.iter().for_each(|secret| known.hide(secret));
        Self {
            redactor: Redactor::new(),
            known,
            blanked: BTreeSet::new(),
        }
    }

    pub fn blanked(self) -> Vec<String> {
        self.blanked.into_iter().collect()
    }

    pub fn tree(&mut self, tree: &Tree) -> Branch {
        let mut doc = tree.doc.as_ref().clone();
        if let Some(common) = doc.common_mut() {
            self.url(common.url);
            for fields in [common.params, common.path_params].into_iter().flatten() {
                self.fields(fields, false);
            }
            self.fields(common.headers, true);
            self.auth(common.auth.as_mut());
        }
        match &mut doc {
            Doc::Collection(doc) => {
                // Environment thuộc về workspace, không đi theo mẫu.
                doc.environments.clear();
                self.fields(&mut doc.headers, true);
                self.auth(doc.auth.as_mut());
                for variable in &mut doc.variables {
                    let text = variable.value.as_ref().map(super::text_of);
                    if text.is_some_and(|text| self.is_secret(&variable.name, &text)) {
                        self.blanked.insert(variable.name.clone());
                        variable.value = None;
                        // Từ nay ai điền vào thì giá trị nằm trong kho mã hóa.
                        variable.secret = true;
                    }
                }
            }
            Doc::Folder(doc) => {
                self.fields(&mut doc.headers, true);
                self.auth(doc.auth.as_mut());
            }
            Doc::Request(doc) => self.request(doc),
            Doc::Environment(_) | Doc::Dataset(_) | Doc::Mock(_) => {}
            Doc::Grpc(doc) => {
                for message in &mut doc.messages {
                    self.text(&mut message.text);
                }
            }
            Doc::WebSocket(doc) => {
                self.text(&mut doc.message.text);
                for message in &mut doc.messages {
                    self.text(&mut message.text);
                }
            }
        }
        let children = tree.children.iter();
        let children = children.map(|one| self.tree(one)).collect();
        Branch {
            doc: self.without_known(doc),
            children,
        }
    }

    fn request(&mut self, doc: &mut RequestDoc) {
        // Mẫu phải tự đủ, không theo request nào trong workspace.
        doc.link = None;
        self.body(&mut doc.body);
        for saved in &mut doc.saved_bodies {
            self.body(&mut saved.body);
        }
        for example in &mut doc.examples {
            self.example(example);
        }
    }

    fn example(&mut self, example: &mut ExampleDoc) {
        if let Some(request) = &mut example.request {
            self.url(&mut request.url);
            self.fields(&mut request.params, false);
            self.fields(&mut request.path_params, false);
            self.fields(&mut request.headers, true);
            self.body(&mut request.body);
        }
        self.fields(&mut example.response.headers, true);
        if example.response.base64 {
            let bytes = decode_base64(&example.response.body).unwrap_or_default();
            if self.known.is_in(&bytes) {
                example.response.body.clear();
            }
        } else {
            self.text(&mut example.response.body);
        }
        // Phần này do app khác ghi, không biết trong đó có gì.
        example.other.clear();
    }

    fn body(&mut self, body: &mut BodyDoc) {
        self.fields(&mut body.form, false);
        for part in &mut body.parts {
            if self.is_secret(&part.name, &part.value) {
                self.blanked.insert(part.name.clone());
                part.value.clear();
            }
        }
        self.text(&mut body.text);
        self.text(&mut body.variables);
    }

    fn fields(&mut self, fields: &mut [Field], headers: bool) {
        for field in fields {
            let Some(value) = field.value.as_mut() else {
                continue;
            };
            let is_login = headers
                && !value.is_empty()
                && !value.contains("{{")
                && self.redactor.field(&field.name, value).contains(MASK);
            if is_login || self.is_secret(&field.name, value) {
                self.blanked.insert(field.name.clone());
                value.clear();
            }
        }
    }

    fn auth(&mut self, auth: Option<&mut AuthDoc>) {
        let Some(auth) = auth else {
            return;
        };
        for (name, value) in &mut auth.params {
            for row in value.as_array_mut().into_iter().flatten() {
                self.extra_param(&auth.kind, row);
            }
            let Value::String(text) = value else {
                continue;
            };
            let is_key = auth.kind == "apikey" && name == "value";
            let is_plain = !text.is_empty() && !text.contains("{{");
            if is_plain && is_key || self.is_secret(name, text) {
                self.blanked.insert(format!("{} · {name}", auth.kind));
                text.clear();
            }
        }
    }

    /// Tham số thêm khi lấy token, tên do người dùng đặt.
    fn extra_param(&mut self, kind: &str, row: &mut Value) {
        let name = row.get("key").and_then(Value::as_str).unwrap_or_default();
        let name = name.to_owned();
        if let Some(Value::String(text)) = row.get_mut("value")
            && !text.contains("{{")
            && self.is_secret(&name, text)
        {
            self.blanked.insert(format!("{kind} · {name}"));
            text.clear();
        }
    }

    fn url(&mut self, url: &mut String) {
        let clean = self.redactor.url(url);
        self.swap(url, &clean, "URL");
        // Tên và mật khẩu viết ngay trong địa chỉ, như `https://ten:matkhau@host`.
        if let Some((scheme, rest)) = url.split_once("://") {
            let end = rest.find('/').unwrap_or(rest.len());
            if let Some(at) = rest[..end].rfind('@')
                && !rest[..at].contains("{{")
            {
                *url = format!("{scheme}://{}", &rest[at + 1..]);
                self.blanked.insert("URL".into());
            }
        }
    }

    fn text(&mut self, text: &mut String) {
        let clean = self.redactor.body(text);
        self.swap(text, &clean, "body");
    }

    fn swap(&mut self, text: &mut String, clean: &str, place: &str) {
        // Chữ gốc đã có sẵn dấu che thì không phân biệt được chỗ nào vừa bị che.
        if clean != text && !text.contains(MASK) {
            *text = clean.replace(MASK, "");
            self.blanked.insert(place.to_owned());
        }
    }

    /// Hỏi bộ che của engine xem một ô mang tên này có phải bí mật không.
    fn is_secret(&self, name: &str, value: &str) -> bool {
        let line = json!({ name: value }).to_string();
        !value.contains(MASK) && self.redactor.body(&line).contains(MASK)
    }

    /// Bỏ cả những bí mật đã biết giá trị, dù nằm ở đâu, ví dụ gõ thẳng trong script.
    fn without_known(&mut self, doc: Doc) -> Doc {
        let Ok(value) = serde_json::to_value(&doc) else {
            return doc;
        };
        let clean = self.known.value(value.clone());
        if clean == value {
            return doc;
        }
        self.blanked.insert(doc.name().to_owned());
        serde_json::from_value(clean).unwrap_or(doc)
    }
}
