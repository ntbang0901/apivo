use s1post_core::{Variable, value_to_text};
use s1post_model::{Extra, RequestDef, UrlDef};
use serde_json::{Map, Value};

use super::{
    body,
    fields::{
        auth_from_model, auth_to_model, describe, description, field, own_headers_over, param,
    },
};
use crate::{Field, RequestDoc};

const PROXY: &str = "proxy";
const CERTIFICATE: &str = "certificate";

pub(super) fn to_model(doc: &RequestDoc, inherited: &[Field]) -> RequestDef {
    RequestDef {
        method: doc.method.clone(),
        url: url_to_model(&doc.url, &doc.params, &doc.path_params),
        headers: own_headers_over(inherited, &doc.headers)
            .iter()
            .map(param)
            .collect(),
        body: body::to_model(&doc.body),
        auth: doc.auth.as_ref().map(auth_to_model),
        ..RequestDef::default()
    }
}

pub(super) fn from_model(request: &RequestDef) -> RequestDoc {
    let (url, params, path_params) = url_from_model(&request.url);
    RequestDoc {
        method: request.method.clone(),
        url,
        params,
        path_params,
        headers: request.headers.iter().map(field).collect(),
        auth: request.auth.as_ref().map(auth_from_model),
        body: body::from_model(request.body.as_ref()),
        ..RequestDoc::default()
    }
}

/// Keys of `request` that the app has no field for yet.
pub(super) fn leftovers(request: &RequestDef) -> Extra {
    let mut rest = request.extra.clone();
    for (key, value) in [(PROXY, &request.proxy), (CERTIFICATE, &request.certificate)] {
        if let Some(value) = value {
            rest.insert(key.into(), value.clone());
        }
    }
    rest
}

pub(super) fn put_back(request: &mut RequestDef, mut rest: Extra) {
    request.proxy = rest.shift_remove(PROXY);
    request.certificate = rest.shift_remove(CERTIFICATE);
    request.extra = rest;
}

pub(super) fn url_to_model(url: &str, params: &[Field], path_params: &[Field]) -> UrlDef {
    let mut def = UrlDef::parse(url);
    def.query.extend(params.iter().map(param));
    def.variables = path_params
        .iter()
        .map(|field| {
            let mut extra = Map::new();
            if let Some(text) = describe(&field.description) {
                extra.insert("description".into(), text);
            }
            Variable {
                extra,
                ..Variable::new(&field.name, field.value.clone().unwrap_or_default())
            }
        })
        .collect();
    def
}

pub(super) fn url_from_model(url: &UrlDef) -> (String, Vec<Field>, Vec<Field>) {
    let text = UrlDef {
        query: vec![],
        // Files from some tools write `"port": ""`, which would leave a stray colon in the URL.
        port: url.port.clone().filter(|port| !port.is_empty()),
        ..url.clone()
    }
    .text();
    let path_params = url
        .variables
        .iter()
        .map(|variable| Field {
            name: variable.key.clone(),
            value: Some(match &variable.value {
                Value::Null => String::new(),
                value => value_to_text(value),
            }),
            description: description(variable.extra.get("description")),
            enabled: true,
        })
        .collect();
    (text, url.query.iter().map(field).collect(), path_params)
}
