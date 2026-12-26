use s1post_store::{BodyDoc, BodyKind, Field, SavedBody};
use serde_json::{Value as Json, json};

use super::{
    Builder, form,
    param::{plain, with_choices},
    text::one_line,
    xml,
};
use crate::{
    model::{Body, Content, ExampleValue, essence, is_json, is_xml},
    schema::Side,
};

const MOST_SAVED: usize = 30;

#[derive(Default)]
pub(super) struct Bodies {
    pub main: BodyDoc,
    /// Mọi body để chọn, gồm cả cái đang dùng: chọn cái khác rồi vẫn quay lại được.
    pub saved: Vec<SavedBody>,
    /// Header `Content-Type`, khi kiểu nội dung khác với kiểu app tự đặt.
    pub media: Option<Field>,
}

/// Một nội dung mẫu: dữ liệu còn phải viết ra theo kiểu nội dung, hoặc chữ đã viết sẵn.
#[derive(Clone, Debug)]
pub(super) enum Sample {
    Data(Json),
    Ready(String),
}

impl<'a> Builder<'_, 'a> {
    pub(super) fn body(&self, body: &Body<'a>) -> Bodies {
        let mut contents: Vec<&Content> = body.contents.iter().collect();
        contents.sort_by_key(|content| !is_json(&content.kind()));
        let mut found: Vec<(String, BodyDoc)> = vec![];
        for content in &contents {
            for (name, sample) in self.samples(content, Side::Request) {
                let body = self.write_body(content, &sample);
                // `application/json`, `text/json` và `application/*+json` hay được kể cùng lúc.
                if name.is_empty() && found.iter().any(|(_, known)| *known == body) {
                    continue;
                }
                let label = match name.as_str() {
                    "" => label(content.media),
                    name if contents.len() == 1 => name.to_owned(),
                    name => format!("{} – {name}", label(content.media)),
                };
                let numbered = (2..).map(|number| format!("{label} {number}"));
                let name = std::iter::once(label.clone())
                    .chain(numbered)
                    .find(|name| found.iter().all(|(known, _)| known != name));
                found.push((name.unwrap_or(label), body));
            }
        }
        found.truncate(MOST_SAVED);
        let Some((_, main)) = found.first() else {
            return Bodies::default();
        };
        // Stripe khai form không có ô nào cho mọi request GET.
        if found.len() == 1 && main.kind == BodyKind::Form && main.form.is_empty() {
            return Bodies::default();
        }
        Bodies {
            main: main.clone(),
            media: contents[0].needs_header(main.kind).map(|media| {
                // Đổi sang body khác thì phải tự sửa header, nên kể ra các kiểu để chọn.
                let all: Vec<&str> = contents.iter().map(|one| one.media).collect();
                Field {
                    description: with_choices("", &all),
                    ..Field::new("Content-Type", media)
                }
            }),
            saved: if found.len() > 1 {
                let saved = |(name, body)| SavedBody { name, body };
                found.into_iter().map(saved).collect()
            } else {
                vec![]
            },
        }
    }

    /// Các mẫu của một nội dung, cái dùng trước đứng đầu. Ví dụ sai so với schema thì nhường chỗ cho mẫu
    /// tự dựng, nhưng vẫn được giữ vì có khi chính schema mới là chỗ ghi sai.
    pub(super) fn samples(&self, content: &Content<'a>, side: Side) -> Vec<(String, Sample)> {
        let mut good = vec![];
        let mut bad = vec![];
        let is_data = is_json(&content.kind()) || form::is_form(&content.kind());
        for example in &content.examples {
            if self.settings.types {
                break;
            }
            let name = [example.summary, example.name]
                .into_iter()
                .find(|name| !name.trim().is_empty());
            let name = one_line(name.unwrap_or_default(), 100);
            match example.value {
                ExampleValue::Raw(text) => good.push((name, Sample::Ready(text.to_owned()))),
                ExampleValue::Data(node) => {
                    if let Some(text) = node.text().filter(|_| !is_data) {
                        good.push((name, Sample::Ready(text.to_owned())));
                        continue;
                    }
                    let (value, is_valid) = self.sampler(side).written(node, content.schema);
                    let list = if is_valid { &mut good } else { &mut bad };
                    list.push((name, Sample::Data(value)));
                }
            }
        }
        if good.is_empty() {
            let made = match content.schema {
                Some(schema) => self.sampler(side).sample(schema),
                None => json!({}),
            };
            good.push((String::new(), Sample::Data(made)));
        }
        good.append(&mut bad);
        good
    }

    fn write_body(&self, content: &Content<'a>, sample: &Sample) -> BodyDoc {
        let kind = self.kind_of(content);
        match kind {
            BodyKind::Form => BodyDoc {
                kind,
                form: self.form(content, sample),
                ..BodyDoc::default()
            },
            BodyKind::Multipart => BodyDoc {
                kind,
                parts: self.parts(content, sample),
                ..BodyDoc::default()
            },
            BodyKind::File => BodyDoc {
                kind,
                ..BodyDoc::default()
            },
            _ => BodyDoc {
                kind,
                text: self.write(content, sample, Side::Request),
                ..BodyDoc::default()
            },
        }
    }

    fn kind_of(&self, content: &Content<'a>) -> BodyKind {
        let kind = content.kind();
        let is_file = || match content.schema {
            Some(schema) => self.schemas.is_file(schema),
            None => content.examples.is_empty(),
        };
        match kind.as_str() {
            kind if is_json(kind) => BodyKind::Json,
            kind if is_xml(kind) => BodyKind::Xml,
            "application/x-www-form-urlencoded" => BodyKind::Form,
            kind if kind.starts_with("multipart/") => BodyKind::Multipart,
            "text/html" => BodyKind::Html,
            "text/javascript" | "application/javascript" => BodyKind::JavaScript,
            kind if kind.starts_with("text/") && !kind.contains('*') => BodyKind::Text,
            kind if ["image/", "audio/", "video/", "font/"]
                .iter()
                .any(|start| kind.starts_with(start)) =>
            {
                BodyKind::File
            }
            "application/octet-stream" | "application/pdf" | "application/zip" => BodyKind::File,
            _ if is_file() => BodyKind::File,
            kind if kind.contains('*') => BodyKind::Json,
            _ => BodyKind::Text,
        }
    }

    /// Viết dữ liệu ra chữ theo kiểu nội dung.
    pub(super) fn write(&self, content: &Content<'a>, sample: &Sample, side: Side) -> String {
        let value = match sample {
            Sample::Ready(text) => return text.clone(),
            Sample::Data(value) => value,
        };
        let kind = content.kind();
        if is_xml(&kind) {
            return xml::write(self.schemas, value, content.schema, side);
        }
        if is_json(&kind) || kind.contains('*') {
            return pretty(value);
        }
        // Mỗi dòng một giá trị.
        if ["ndjson", "jsonl", "json-seq", "json-lines"]
            .iter()
            .any(|one| kind.contains(one))
        {
            let lines = value.as_array().cloned().unwrap_or(vec![value.clone()]);
            return lines.iter().map(|line| format!("{line}\n")).collect();
        }
        match value {
            Json::Object(_) | Json::Array(_) => pretty(value),
            value => plain(value),
        }
    }
}

pub(super) fn pretty(value: &Json) -> String {
    serde_json::to_string_pretty(value).unwrap_or_default()
}

fn label(media: &str) -> String {
    match essence(media).as_str() {
        "application/json" => "JSON".into(),
        "application/xml" | "text/xml" => "XML".into(),
        _ => media.to_owned(),
    }
}

impl Content<'_> {
    /// Kiểu nội dung khi nó khác với kiểu mà app tự đặt cho loại body này.
    fn needs_header(&self, kind: BodyKind) -> Option<String> {
        let own = match kind {
            BodyKind::Json => "application/json",
            BodyKind::Xml => "application/xml",
            BodyKind::Html => "text/html",
            BodyKind::JavaScript => "application/javascript",
            BodyKind::Text => "text/plain",
            BodyKind::File => "",
            // App tự đặt, vì `boundary` chỉ biết lúc gửi.
            _ => return None,
        };
        let is_known = self.kind() == own || self.media.contains('*') || !self.media.contains('/');
        (!is_known).then(|| self.media.trim().to_owned())
    }
}
