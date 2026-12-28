//! Workspace files may go to Git, while captured traffic or hand-written commands often carry real tokens.
//! Secret values become secret variables of the collection, leaving only the variable name behind.

mod address;
mod graphql;
mod json;
mod script;
mod vault;
mod xml;

#[cfg(test)]
mod tests;

use s1post_store::{
    AuthDoc, BodyDoc, BodyKind, Doc, ExampleDoc, Field, GrpcDoc, RequestDoc, Tree, VariableDoc,
    WebSocketDoc,
};
use serde_json::Value;

use self::vault::Vault;
use super::{each_doc, each_script, each_text};
use crate::{Beside, Bundle, looks_secret};

/// Stands in for a secret seen only in a saved response, which needs no variable.
const HIDDEN: &str = "[hidden]";

/// The note lists at most this many variable names.
const NAMED_IN_NOTE: usize = 8;

/// Schemes that precede the secret part of `Authorization`.
const SCHEMES: [&str; 5] = ["Bearer", "Basic", "Token", "ApiKey", "Digest"];

/// Auth params holding a password or key.
const SECRET_PARAMS: [&str; 12] = [
    "password",
    "token",
    "accessToken",
    "refreshToken",
    "clientSecret",
    "consumerSecret",
    "tokenSecret",
    "secretKey",
    "sessionToken",
    "secret",
    "privateKey",
    "authKey",
];

/// Hide every secret of a collection. `environments` are those read from the same source: their secret
/// values must not be copied into requests either.
pub(crate) fn hide_secrets(tree: &mut Tree, beside: &dyn Beside, bundle: &mut Bundle) {
    let mut vault = Vault::default();
    for name in beside.environment_variables() {
        vault.reserve(&name);
    }
    let secrets = |variables: &[VariableDoc], vault: &mut Vault| {
        for variable in variables {
            vault.reserve(&variable.name);
            if let Some(Value::String(value)) = &variable.value
                && variable.secret
                && !value.is_empty()
            {
                vault.learn(value, &variable.name);
            }
        }
    };
    if let Doc::Collection(doc) = tree.doc.as_ref() {
        secrets(&doc.variables, &mut vault);
    }
    for environment in &bundle.environments {
        secrets(&environment.variables, &mut vault);
    }
    each_doc(tree, &mut |_, doc| {
        match doc {
            Doc::Collection(doc) => {
                headers(&mut doc.headers, &mut vault);
                auth(doc.auth.as_mut(), &mut vault);
            }
            Doc::Folder(doc) => {
                headers(&mut doc.headers, &mut vault);
                auth(doc.auth.as_mut(), &mut vault);
            }
            Doc::Request(doc) => request(doc, &mut vault),
            Doc::WebSocket(doc) => socket(doc, &mut vault),
            Doc::Grpc(doc) => grpc(doc, &mut vault),
            Doc::Environment(_) | Doc::Dataset(_) | Doc::Mock(_) => {}
        }
        each_script(doc, &mut |source| script::hide(source, &mut vault));
    });
    each_doc(tree, &mut |_, doc| {
        let own_variables = matches!(doc, Doc::Collection(_));
        if !own_variables {
            each_text(doc, &mut |text| vault.scrub(text));
        }
        // Scripts are revisited once every secret is known, including values found in later items.
        each_script(doc, &mut |source| script::hide(source, &mut vault));
        match doc {
            Doc::Collection(doc) => vault.scrub(&mut doc.description),
            Doc::Folder(doc) => vault.scrub(&mut doc.description),
            Doc::Request(doc) => {
                vault.scrub(&mut doc.description);
                for example in &mut doc.examples {
                    scrub_example(example, &vault);
                }
            }
            Doc::WebSocket(doc) => vault.scrub(&mut doc.description),
            Doc::Grpc(doc) => vault.scrub(&mut doc.description),
            Doc::Environment(_) | Doc::Dataset(_) | Doc::Mock(_) => {}
        }
    });
    add_to_collection(tree, bundle, vault);
}

fn add_to_collection(tree: &mut Tree, bundle: &mut Bundle, vault: Vault) {
    let added = vault.into_added();
    if added.is_empty() {
        return;
    }
    let names: Vec<&str> = added.iter().map(|(name, _)| name.as_str()).collect();
    // A browser capture may hold a thousand different cookies.
    let shown = names[..names.len().min(NAMED_IN_NOTE)].join(", ");
    let more = match names.len().saturating_sub(NAMED_IN_NOTE) {
        0 => String::new(),
        more => format!(" and {more} more"),
    };
    bundle.note(
        tree.doc.name(),
        format!(
            "Secret values moved into secret variables of the collection ({}): {shown}{more}. These tokens, cookies \
            and passwords were written directly; workspace files do not contain them",
            names.len()
        ),
    );
    if let Doc::Collection(doc) = std::sync::Arc::make_mut(&mut tree.doc) {
        doc.variables
            .extend(added.into_iter().map(|(name, value)| VariableDoc {
                secret: true,
                ..VariableDoc::new(name, value)
            }));
    }
}

fn request(doc: &mut RequestDoc, vault: &mut Vault) {
    headers(&mut doc.headers, vault);
    auth(doc.auth.as_mut(), vault);
    named(&mut doc.params, vault);
    named(&mut doc.path_params, vault);
    url_password(&mut doc.url, vault);
    let bodies = doc.saved_bodies.iter_mut().map(|saved| &mut saved.body);
    for body in std::iter::once(&mut doc.body).chain(bodies) {
        named(&mut body.form, vault);
        for part in &mut body.parts {
            if looks_secret(&part.name, "") {
                vault.replace(&mut part.value, &variable_name(&part.name));
            }
        }
        body_text(body, vault);
    }
    for example in &mut doc.examples {
        if let Some(sent) = &mut example.request {
            headers(&mut sent.headers, vault);
            named(&mut sent.params, vault);
            named(&mut sent.body.form, vault);
            url_password(&mut sent.url, vault);
            body_text(&mut sent.body, vault);
        }
    }
}

/// Opening messages often carry the sign-in, since a browser cannot set headers when connecting.
fn socket(doc: &mut WebSocketDoc, vault: &mut Vault) {
    headers(&mut doc.headers, vault);
    auth(doc.auth.as_mut(), vault);
    named(&mut doc.params, vault);
    named(&mut doc.path_params, vault);
    url_password(&mut doc.url, vault);
    let saved = doc.messages.iter_mut().map(|saved| &mut saved.text);
    for text in std::iter::once(&mut doc.message.text).chain(saved) {
        json::hide(text, &mut |key, value| {
            vault.keep(value, &variable_name(key))
        });
    }
}

fn grpc(doc: &mut GrpcDoc, vault: &mut Vault) {
    headers(&mut doc.metadata, vault);
    auth(doc.auth.as_mut(), vault);
    url_password(&mut doc.url, vault);
    for message in &mut doc.messages {
        json::hide(&mut message.text, &mut |key, value| {
            vault.keep(value, &variable_name(key))
        });
    }
}

/// Secrets inside body text: JSON, XML, or arguments written in a GraphQL query.
fn body_text(body: &mut BodyDoc, vault: &mut Vault) {
    for text in [&mut body.text, &mut body.variables] {
        json::hide(text, &mut |key, value| {
            vault.keep(value, &variable_name(key))
        });
        json::each_query(text, &mut |query| graphql::hide(query, vault));
    }
    if body.kind == BodyKind::GraphQl {
        graphql::hide(&mut body.query, vault);
    } else if body.kind != BodyKind::Json {
        xml::hide(&mut body.text, &mut |name, value| {
            vault.keep(value, &variable_name(name))
        });
    }
}

/// Mask a token in an address used as a name, where a variable cannot go.
pub(crate) fn mask_address(text: &mut String) {
    address::hide(text, &mut |_, _| Some(HIDDEN.to_owned()));
}

/// A response is a document to look back at, so its secrets only need masking, not variables.
fn scrub_example(example: &mut ExampleDoc, vault: &Vault) {
    let response = &mut example.response;
    for header in &mut response.headers {
        let is_cookie = header.name.eq_ignore_ascii_case("set-cookie");
        if let Some(value) = &mut header.value {
            if is_cookie {
                hide_cookie(value);
            } else if secret_header(&header.name).is_some() {
                *value = HIDDEN.to_owned();
            }
            vault.scrub(value);
            mask_address(value);
        }
    }
    if !response.base64 {
        let hidden = &mut |_: &str, _: &str| Some(HIDDEN.to_owned());
        vault.scrub(&mut response.body);
        json::hide(&mut response.body, hidden);
        xml::hide(&mut response.body, hidden);
        address::hide(&mut response.body, hidden);
    }
    if let Some(sent) = &mut example.request {
        vault.scrub(&mut sent.url);
        vault.scrub(&mut sent.body.text);
        vault.scrub(&mut sent.body.variables);
        let fields = sent.headers.iter_mut().chain(&mut sent.params);
        for field in fields.chain(&mut sent.body.form) {
            if let Some(value) = &mut field.value {
                vault.scrub(value);
            }
        }
    }
}

/// Keep the cookie name and attributes, mask the value.
fn hide_cookie(value: &mut String) {
    let lines: Vec<String> = value
        .lines()
        .map(|line| {
            let (pair, rest) = line.split_once(';').unwrap_or((line, ""));
            let name = pair.split_once('=').map_or(pair, |(name, _)| name);
            let rest = match rest {
                "" => String::new(),
                rest => format!(";{rest}"),
            };
            format!("{name}={HIDDEN}{rest}")
        })
        .collect();
    *value = lines.join("\n");
}

/// Variable name for the value of a secret header, `None` when the header carries no secret.
fn secret_header(name: &str) -> Option<&'static str> {
    match name.to_ascii_lowercase().as_str() {
        "authorization" | "proxy-authorization" | "x-auth-token" | "x-access-token" => {
            Some("token")
        }
        "cookie" => Some("cookie"),
        "x-api-key" | "api-key" | "apikey" | "x-goog-api-key" => Some("apiKey"),
        "private-token" | "x-csrf-token" | "x-xsrf-token" | "x-amz-security-token" => Some("token"),
        _ => None,
    }
}

fn headers(headers: &mut [Field], vault: &mut Vault) {
    for header in headers {
        let Some(value) = &mut header.value else {
            continue;
        };
        // `Referer` and similar headers copy the address, token included.
        if value.contains("://") {
            address::hide(value, &mut |name, secret| {
                vault.keep(secret, &variable_name(name))
            });
        }
        // Custom headers such as `token` carry real keys too.
        let named = secret_header(&header.name).map(str::to_owned);
        let Some(name) = named
            .or_else(|| looks_secret(&header.name, value).then(|| variable_name(&header.name)))
        else {
            continue;
        };
        let name = name.as_str();
        // In `Bearer abc` only `abc` is secret; keep the word in front so the request stays readable.
        let split = value
            .split_once(' ')
            .filter(|(scheme, _)| SCHEMES.iter().any(|one| one.eq_ignore_ascii_case(scheme)));
        match split {
            Some((scheme, secret)) => {
                if let Some(new) = vault.keep(secret.trim(), name) {
                    *value = format!("{scheme} {new}");
                }
            }
            None => vault.replace(value, name),
        }
    }
}

fn named(fields: &mut [Field], vault: &mut Vault) {
    for field in fields {
        if let Some(value) = &mut field.value
            && looks_secret(&field.name, value)
        {
            vault.replace(value, &variable_name(&field.name));
        }
    }
}

fn auth(auth: Option<&mut AuthDoc>, vault: &mut Vault) {
    let Some(auth) = auth else { return };
    let is_api_key = auth.kind == "apikey";
    for (name, value) in &mut auth.params {
        // Extra params for the token request, one `key`, `value` pair per line.
        if let Value::Array(rows) = value {
            extras(rows, vault);
            continue;
        }
        let Value::String(value) = value else {
            continue;
        };
        // With an API key, `key` is the header name and `value` is the actual key.
        if SECRET_PARAMS.contains(&name.as_str()) || is_api_key && name == "value" {
            let wanted = match name.as_str() {
                "accessToken" => "token",
                "value" => "apiKey",
                name => name,
            };
            vault.replace(value, wanted);
        }
    }
}

fn extras(rows: &mut [Value], vault: &mut Vault) {
    for row in rows {
        let key = row["key"].as_str().unwrap_or_default().to_owned();
        if let Some(Value::String(value)) = row.get_mut("value")
            && looks_secret(&key, value)
        {
            vault.replace(value, &variable_name(&key));
        }
    }
}

fn url_password(url: &mut String, vault: &mut Vault) {
    let Some((scheme, rest)) = url.split_once("://") else {
        return;
    };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let Some((user, host)) = rest[..end].rsplit_once('@') else {
        return;
    };
    let Some((user, password)) = user.split_once(':') else {
        return;
    };
    if let Some(new) = vault.keep(password, "password") {
        *url = format!("{scheme}://{user}:{new}@{host}{}", &rest[end..]);
    }
}

/// `client_secret` stays `client_secret`, `X-Api Key` becomes `X_Api_Key`.
fn variable_name(name: &str) -> String {
    let keep = |c: char| {
        if c.is_alphanumeric() || c == '_' {
            c
        } else {
            '_'
        }
    };
    name.chars().map(keep).collect()
}
