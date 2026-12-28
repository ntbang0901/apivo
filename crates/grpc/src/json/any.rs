//! `google.protobuf.Any`: a known inner type is written out as fields, an unknown one keeps its bytes.

use base64::{Engine, engine::general_purpose::STANDARD};
use prost_reflect::{DynamicMessage, ReflectMessage, Value};

use super::write::Writer;

impl Writer {
    pub(super) fn any(&mut self, message: &DynamicMessage) {
        let url = message.get_field_by_name("type_url");
        let url = url.as_deref().and_then(Value::as_str).unwrap_or_default();
        let data = message.get_field_by_name("value");
        let data = data
            .as_deref()
            .and_then(Value::as_bytes)
            .cloned()
            .unwrap_or_default();
        if url.is_empty() && data.is_empty() {
            self.text.push_str("{}");
            return;
        }
        let name = url.rsplit('/').next().unwrap_or(url);
        let pool = message.descriptor().parent_pool().clone();
        let inner = pool
            .get_message_by_name(name)
            .and_then(|kind| DynamicMessage::decode(kind, data.clone()).ok());
        self.text.push('{');
        self.depth += 1;
        self.break_line();
        self.key("@type");
        self.string(url);
        match inner {
            Some(inner) => {
                let full = inner.descriptor().full_name().to_owned();
                if full.starts_with("google.protobuf.") && full != "google.protobuf.Empty" {
                    self.text.push(',');
                    self.break_line();
                    self.key("value");
                    self.message(&inner);
                } else {
                    let start = self.text.len();
                    self.depth -= 1;
                    self.message(&inner);
                    self.depth += 1;
                    // Put the fields of the inner message after "@type".
                    let body = self.text.split_off(start);
                    let body = &body[1..body.len() - 1];
                    if !body.trim().is_empty() {
                        self.text.push(',');
                        self.text.push_str(body.trim_end());
                    }
                }
            }
            None => {
                self.text.push(',');
                self.break_line();
                self.key("value");
                self.string(&STANDARD.encode(&data));
            }
        }
        self.depth -= 1;
        self.break_line();
        self.text.push('}');
    }
}
