//! HTTP Request with what JMeter merges into it from above: defaults, headers, authorization.

use s1post_store::{AuthDoc, Field, RequestDoc};
use serde_json::{Map, Value};

use super::{
    convert::Converter,
    functions::expand,
    plan::{flag, items, prop},
};
use crate::{
    legacy::{address::take_login, secrets},
    xml::Element,
};

mod body;

/// `HTTP Request Defaults` merged from the outside in.
#[derive(Clone, Default)]
pub struct Defaults {
    protocol: String,
    domain: String,
    port: String,
    path: String,
    timeout: String,
    arguments: Vec<Argument>,
}

#[derive(Clone)]
struct Argument {
    name: String,
    value: String,
    use_equals: bool,
}

#[derive(Clone)]
pub struct Login {
    url: String,
    username: String,
    password: String,
    domain: String,
    mechanism: String,
}

fn arguments(element: &Element) -> Vec<Argument> {
    items(element, "HTTPsampler.Arguments", "Arguments.arguments")
        .into_iter()
        .map(|one| Argument {
            name: prop(one, "Argument.name"),
            value: prop(one, "Argument.value"),
            use_equals: prop(one, "HTTPArgument.use_equals") != "false",
        })
        .collect()
}

impl Defaults {
    /// The element closer to the request overrides the fields it fills.
    pub fn add(&mut self, element: &Element) {
        let take = |slot: &mut String, name: &str| {
            let value = prop(element, name);
            if !value.trim().is_empty() {
                *slot = value.trim().to_owned();
            }
        };
        take(&mut self.protocol, "HTTPSampler.protocol");
        take(&mut self.domain, "HTTPSampler.domain");
        take(&mut self.port, "HTTPSampler.port");
        take(&mut self.path, "HTTPSampler.path");
        take(&mut self.timeout, "HTTPSampler.response_timeout");
        self.arguments.extend(arguments(element));
    }
}

pub fn logins(element: &Element) -> Vec<Login> {
    items(element, "", "AuthManager.auth_list")
        .into_iter()
        .map(|one| Login {
            url: prop(one, "Authorization.url"),
            username: prop(one, "Authorization.username"),
            password: prop(one, "Authorization.password"),
            domain: prop(one, "Authorization.domain"),
            mechanism: prop(one, "Authorization.mechanism"),
        })
        .filter(|one| !one.username.is_empty())
        .collect()
}

pub fn headers(element: &Element) -> Vec<(String, String)> {
    items(element, "", "HeaderManager.headers")
        .into_iter()
        .map(|one| (prop(one, "Header.name"), prop(one, "Header.value")))
        .filter(|(name, _)| !name.is_empty())
        .collect()
}

/// Headers declared at an inner level replace outer ones of the same name.
pub fn merge_headers(into: &mut Vec<(String, String)>, more: Vec<(String, String)>) {
    for (name, value) in more {
        into.retain(|(known, _)| !known.eq_ignore_ascii_case(&name));
        into.push((name, value));
    }
}

/// What the levels above set for a request.
pub struct Inherited<'a> {
    pub defaults: &'a Defaults,
    pub headers: &'a [(String, String)],
    pub logins: &'a [Login],
}

impl Converter<'_> {
    pub fn request(&mut self, element: &Element, inherited: &Inherited) -> RequestDoc {
        let defaults = inherited.defaults;
        let own = |name: &str, default: &str| {
            let value = prop(element, name);
            match value.trim() {
                "" => default.to_owned(),
                value => value.to_owned(),
            }
        };
        let protocol = own("HTTPSampler.protocol", &defaults.protocol);
        let domain = own("HTTPSampler.domain", &defaults.domain);
        let port = own("HTTPSampler.port", &defaults.port);
        let path = own("HTTPSampler.path", &defaults.path);
        let method = own("HTTPSampler.method", "GET").to_uppercase();
        let mut change = |text: &str| expand(text, &mut self.found);
        let (protocol, domain, port, path) = (
            change(&protocol),
            change(&domain),
            change(&port),
            change(&path),
        );
        let address = address(&protocol, &domain, &port, &path);
        let (address, own_login) = take_login(address, &mut self.variables);
        let mut arguments = arguments(element);
        arguments.extend(defaults.arguments.iter().cloned());
        for argument in &mut arguments {
            argument.name = change(&argument.name);
            argument.value = change(&argument.value);
        }
        let mut headers = inherited.headers.to_vec();
        for (_, value) in &mut headers {
            *value = change(value);
        }
        let auth = self.login(&address, inherited.logins).or(own_login);
        let mut doc = RequestDoc {
            method,
            auth,
            ..RequestDoc::default()
        };
        // An unset field takes JMeter's default; only explicitly turning both kinds off stops following.
        let follows = |name: &str| prop(element, name).trim() != "false";
        if !follows("HTTPSampler.follow_redirects") && !flag(element, "HTTPSampler.auto_redirects")
        {
            doc.settings.follow_redirects = Some(false);
        }
        let timeout = own("HTTPSampler.response_timeout", &defaults.timeout);
        doc.settings.timeout_ms = timeout.parse().ok().filter(|ms| *ms > 0);
        self.address(&mut doc, &address);
        for (name, value) in headers {
            let value = secrets::hide_header(&mut self.variables, &name, &value);
            doc.headers.push(Field::new(name, value));
        }
        self.body(element, &mut doc, arguments);
        secrets::hide_params(&mut self.variables, &mut doc.params);
        secrets::hide_body(&mut self.variables, &mut doc);
        doc
    }

    fn address(&mut self, doc: &mut RequestDoc, address: &str) {
        let origin = address.split_once("://").map_or(address, |(_, rest)| {
            rest.split(['/', '?']).next().unwrap_or_default()
        });
        // A server that still has variables is kept as is, it cannot be gathered into `baseUrl`.
        if origin.contains("{{") {
            let (url, query) = address.split_once('?').unwrap_or((address, ""));
            doc.url = url.to_owned();
            doc.params = query
                .split('&')
                .filter(|pair| !pair.is_empty())
                .map(|pair| {
                    let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
                    Field::new(name, value)
                })
                .collect();
        } else {
            let found = self.addresses.of(address, None);
            doc.url = found.url;
            doc.params = found.params;
        }
    }

    fn login(&mut self, address: &str, logins: &[Login]) -> Option<AuthDoc> {
        let login = logins.iter().find(|login| {
            let prefix = expand(&login.url, &mut self.found);
            address.starts_with(prefix.trim_end_matches('/'))
        })?;
        let username = expand(&login.username, &mut self.found);
        let mut password = expand(&login.password, &mut self.found);
        if !password.is_empty() && !password.contains("{{") {
            password = format!("{{{{{}}}}}", self.variables.secret("password", &password));
        }
        let kind = match login.mechanism.as_str() {
            "DIGEST" => "digest",
            "KERBEROS" => {
                self.note_here("Kerberos auth is not supported, the request uses NTLM");
                "ntlm"
            }
            _ if !login.domain.is_empty() => "ntlm",
            _ => "basic",
        };
        let mut params = Map::new();
        for (key, value) in [("username", username), ("password", password)] {
            params.insert(key.into(), Value::String(value));
        }
        if !login.domain.is_empty() {
            params.insert("domain".into(), login.domain.clone().into());
        }
        Some(AuthDoc {
            kind: kind.into(),
            params,
        })
    }
}

fn address(protocol: &str, domain: &str, port: &str, path: &str) -> String {
    if path.starts_with("http://") || path.starts_with("https://") {
        return path.to_owned();
    }
    let protocol = match protocol {
        "" => "http".to_owned(),
        protocol => protocol.to_lowercase(),
    };
    let port = match (protocol.as_str(), port) {
        (_, "") | ("http", "80") | ("https", "443") => String::new(),
        (_, port) => format!(":{port}"),
    };
    let slash = if path.is_empty() || path.starts_with(['/', '?']) {
        ""
    } else {
        "/"
    };
    match domain {
        // Without a server the user fills in the `baseUrl` variable.
        "" => format!("{{{{host}}}}{slash}{path}"),
        domain => format!("{protocol}://{domain}{port}{slash}{path}"),
    }
}
