//! Dịch vụ SOAP tả bằng WSDL 1.1 hoặc 2.0.

mod build;
mod envelope;
mod load;
mod model;
#[cfg(test)]
mod tests;
mod v11;
mod v20;

use s1post_exchange::{Beside, Bundle, Chosen, Format, OptionSpec, Source, Unreadable, xml};

use crate::{
    format::{choice, toggle},
    xsd::{Schemas, XSD},
};
use load::{Sources, WSDL_11, WSDL_20};
use model::Soap;

pub struct Wsdl;

const OPTIONS: &[OptionSpec] = &[
    choice("soapVersion", &["1.1", "1.2"]),
    toggle("optionalElements", true),
    toggle("examples", true),
];

impl Format for Wsdl {
    fn id(&self) -> &'static str {
        "wsdl"
    }

    fn name(&self) -> &'static str {
        "WSDL"
    }

    fn options(&self) -> &'static [OptionSpec] {
        OPTIONS
    }

    fn recognizes(&self, source: &Source) -> bool {
        xml::root(source.bytes).is_some_and(|(namespace, name)| {
            (namespace == WSDL_11 && name == "definitions")
                || (namespace == WSDL_20 && name == "description")
        })
    }

    fn read(
        &self,
        source: &Source,
        options: &Chosen,
        beside: &dyn Beside,
    ) -> Result<Bundle, Unreadable> {
        let sources = load::load(source.bytes, beside)?;
        let api = match &*sources.files[0].document.root.namespace {
            WSDL_20 => v20::read(&sources),
            _ => v11::read(&sources),
        };
        if api.ports.iter().all(|port| port.operations.is_empty()) {
            let reason = api.notes.first().or(sources.missing.first());
            return Err(Unreadable::new(match reason {
                Some(reason) => format!("WSDL này không có operation SOAP nào dùng được. {reason}"),
                None => "WSDL này không khai operation SOAP nào".into(),
            }));
        }
        let schemas = schemas(&sources);
        let mut prefixes = vec![];
        for file in &sources.files {
            build::declared_prefixes(&file.document.root, &mut prefixes);
        }
        let name = [
            &api.name,
            api.ports.first().map_or(&api.name, |port| &port.service),
        ]
        .into_iter()
        .rev()
        .find(|name| !name.is_empty())
        .cloned()
        .unwrap_or_else(|| file_stem(source.name));
        let input = build::Input {
            api: &api,
            schemas: &schemas,
            prefixes: &prefixes,
            from: beside.address(),
            name,
        };
        let settings = build::Settings {
            soap: match options.choice("soapVersion") {
                "1.2" => Soap::V12,
                _ => Soap::V11,
            },
            fill_optional: options.toggle("optionalElements"),
            examples: options.toggle("examples"),
        };
        let mut bundle = build::build(&input, settings);
        for reason in &sources.missing {
            bundle.note("", reason.clone());
        }
        security_notes(&sources, &mut bundle);
        Ok(bundle)
    }
}

fn schemas(sources: &Sources) -> Schemas<'_> {
    let mut schemas = Schemas::default();
    for file in &sources.files {
        let root = &file.document.root;
        let mut all = vec![root];
        all.extend(root.descendants());
        let is_schema =
            |element: &&xml::Element| element.name == "schema" && &*element.namespace == XSD;
        for schema in all.into_iter().filter(is_schema) {
            schemas.add(schema, &file.inherited);
        }
    }
    schemas
}

/// WS-Security khai bằng WS-Policy thì app chưa tự thêm được vào phong bì.
fn security_notes(sources: &Sources, bundle: &mut Bundle) {
    let asks = |wanted: &str| {
        sources.files.iter().any(|file| {
            let all = file.document.root.descendants();
            all.iter().any(|element| element.name == wanted)
        })
    };
    if asks("UsernameToken") || asks("X509Token") || asks("SamlToken") {
        bundle.note(
            "",
            "Dịch vụ đòi WS-Security. App chưa tự thêm phần này, hãy viết thẻ wsse:Security vào \
             <soapenv:Header> của request",
        );
    }
    if asks("UsingAddressing") || asks("Addressing") {
        bundle.note(
            "",
            "Dịch vụ dùng WS-Addressing. Nếu server đòi, hãy thêm các thẻ wsa:Action, wsa:To vào \
             <soapenv:Header>",
        );
    }
}

/// Tên file không kèm đuôi, khi WSDL không tự đặt tên.
fn file_stem(name: &str) -> String {
    let stem = name.split(['.', '?']).find(|part| !part.is_empty());
    stem.unwrap_or("WSDL").to_owned()
}
