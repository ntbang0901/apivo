//! Insomnia: file xuất v4 (JSON, YAML), v5 (YAML) và thư mục dữ liệu của app trên máy.
//!
//! Cả ba được đưa về cùng một danh sách phần tử như file v4, rồi dựng thành collection một lần.

mod auth;
mod build;
mod database;
mod request;
mod template;
mod v5;

use serde_json::Value;

use crate::{
    Beside, Bundle, Chosen, Format, Source, Unreadable,
    foreign::{self, field_of, list_of},
    text::{decode, top_keys},
    yaml::{self, top_value},
};

pub(crate) use database::WORKSPACES;

pub struct Insomnia;

impl Format for Insomnia {
    fn id(&self) -> &'static str {
        "insomnia"
    }

    fn name(&self) -> &'static str {
        "Insomnia"
    }

    fn recognizes(&self, source: &Source) -> bool {
        if source.name == WORKSPACES {
            return true;
        }
        let head = source.head();
        if head.trim_start().starts_with('{') {
            let keys = top_keys(&head);
            return keys.contains(&"__export_format")
                || keys.contains(&"_type") && head.contains("\"export\"");
        }
        top_value(&head, "__export_format").is_some()
            || top_value(&head, "type").is_some_and(|kind| kind.contains(".insomnia.rest/"))
    }

    fn read(&self, source: &Source, _: &Chosen, beside: &dyn Beside) -> Result<Bundle, Unreadable> {
        let mut bundle = Bundle::default();
        let resources = if source.name == WORKSPACES {
            database::resources(source.bytes, beside, &mut bundle)
        } else {
            exported(source.bytes)?
        };
        build::build(&resources, beside, &mut bundle);
        if bundle.collections.is_empty() && bundle.environments.is_empty() {
            bundle.note("", "không có collection hay môi trường nào trong này");
        }
        foreign::unique_notes(&mut bundle);
        Ok(bundle)
    }
}

fn exported(bytes: &[u8]) -> Result<Vec<Value>, Unreadable> {
    let text = decode(bytes);
    let documents: Vec<Value> = if text.trim_start().starts_with('{') {
        vec![foreign::json(bytes)?]
    } else {
        yaml::parse_all(bytes)?
    };
    let mut resources = vec![];
    for document in &documents {
        let kind = field_of(document, "type");
        if kind.contains(".insomnia.rest/") {
            resources.extend(v5::resources(document, &kind));
        } else if document.get("resources").is_some() {
            resources.extend_from_slice(list_of(document, "resources"));
        } else {
            return Err(Unreadable::new(
                "file xuất của Insomnia phải có mục resources hoặc type: …insomnia.rest/…",
            ));
        }
    }
    Ok(resources)
}

#[cfg(test)]
mod tests;
