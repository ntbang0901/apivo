//! Bruno: thư mục file `.bru`, thư mục OpenCollection YAML, và file JSON đã xuất.

mod assert;
mod auth;
mod bru;
mod build;
mod export;
mod folder;
mod request;
mod run;
mod shape;

use serde_json::Value;

use crate::{
    Beside, Bundle, Chosen, Format, Source, Unreadable,
    foreign::{self, field_of, list_of},
    text::{decode, top_keys},
    yaml::{self, top_value},
};

pub struct Bruno;

/// File đứng đầu một thư mục collection.
const BRU_ROOT: &str = "bruno.json";

impl Format for Bruno {
    fn id(&self) -> &'static str {
        "bruno"
    }

    fn name(&self) -> &'static str {
        "Bruno"
    }

    fn recognizes(&self, source: &Source) -> bool {
        let head = source.head();
        match source.name {
            BRU_ROOT => true,
            "opencollection.yml" | "opencollection.yaml" => true,
            name if name.ends_with(".bru") => head
                .lines()
                .any(|line| matches!(line.trim_end(), "meta {" | "vars {" | "vars:secret [")),
            _ if head.trim_start().starts_with('{') => {
                let text = decode(source.bytes);
                let keys = top_keys(&text);
                let has = |key: &str| keys.contains(&key);
                has("items") && has("version") && has("name") && text.contains("-request\"")
            }
            _ => top_value(&head, "opencollection").is_some(),
        }
    }

    fn read(&self, source: &Source, _: &Chosen, beside: &dyn Beside) -> Result<Bundle, Unreadable> {
        let mut bundle = Bundle::default();
        match source.name {
            BRU_ROOT => {
                let config = foreign::json(source.bytes)?;
                let name = field_of(&config, "name");
                let has_certificates = !list_of(&config["clientCertificates"], "certs").is_empty();
                for (found, what) in [
                    (has_certificates, "chứng chỉ client"),
                    (config["proxy"]["enabled"] == Value::Bool(true), "proxy"),
                ] {
                    if found {
                        bundle.note(
                            &name,
                            format!("{what} của collection không được nhập, hãy đặt lại trong phần Cài đặt"),
                        );
                    }
                }
                build::collection(
                    &folder::bru(&name, beside, &mut bundle),
                    beside,
                    &mut bundle,
                );
            }
            name if name.ends_with(".bru") => {
                single(name, source.bytes, beside, &mut bundle)?;
            }
            _ if source.head().trim_start().starts_with('{') => {
                let export = foreign::json(source.bytes)?;
                build::collection(&export::collection(&export), beside, &mut bundle);
            }
            _ => {
                let mut document: Value = yaml::parse(source.bytes)?;
                if !document.is_object() {
                    return Err(Unreadable::new(
                        "file opencollection.yml phải có các mục như info, không phải một giá trị lẻ",
                    ));
                }
                if document.get("items").is_none() {
                    folder::yaml(&mut document, beside, &mut bundle);
                }
                build::collection(&document, beside, &mut bundle);
            }
        }
        foreign::unique_notes(&mut bundle);
        Ok(bundle)
    }
}

/// Một file `.bru` chọn riêng: một request, hoặc một môi trường.
fn single(
    name: &str,
    bytes: &[u8],
    beside: &dyn Beside,
    bundle: &mut Bundle,
) -> Result<(), Unreadable> {
    let blocks = bru::parse(&decode(bytes))?;
    let stem = name.trim_end_matches(".bru");
    if blocks
        .iter()
        .all(|block| matches!(block.name.as_str(), "vars" | "vars:secret" | "color"))
    {
        build::environments(&[shape::environment(stem, &blocks)], bundle);
        return Ok(());
    }
    let document = serde_json::json!({
        "info": { "name": stem },
        "items": [shape::request(&blocks)],
    });
    build::collection(&document, beside, bundle);
    Ok(())
}

#[cfg(test)]
mod tests;
