//! HTTP Request cùng những gì JMeter gộp vào nó từ cấp trên: mặc định, header, đăng nhập.

use s1post_store::{AuthDoc, BodyDoc, BodyKind, Field, PartDoc, PartKind, RequestDoc};
use serde_json::{Map, Value};

use super::{
    convert::Converter,
    functions::expand,
    plan::{flag, items, prop},
};
use crate::{legacy::secrets, xml::Element};

/// Mặc định của `HTTP Request Defaults` đã gộp từ ngoài vào trong.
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
    /// Phần tử gần request hơn ghi đè những ô nó có điền.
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

/// Header khai ở cấp trong thay header cùng tên của cấp ngoài.
pub fn merge_headers(into: &mut Vec<(String, String)>, more: Vec<(String, String)>) {
    for (name, value) in more {
        into.retain(|(known, _)| !known.eq_ignore_ascii_case(&name));
        into.push((name, value));
    }
}

/// Những gì cấp trên đặt cho một request.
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
        let auth = self.login(&address, inherited.logins);
        let mut doc = RequestDoc {
            method,
            auth,
            ..RequestDoc::default()
        };
        // Ô không ghi là mặc định của JMeter; chỉ khi ghi rõ là tắt cả hai kiểu mới thôi theo.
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
        secrets::hide_body(&mut self.variables, &mut doc);
        doc
    }

    fn address(&mut self, doc: &mut RequestDoc, address: &str) {
        let origin = address.split_once("://").map_or(address, |(_, rest)| {
            rest.split(['/', '?']).next().unwrap_or_default()
        });
        // Máy chủ còn biến thì giữ nguyên, không gom được thành `baseUrl`.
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
        for field in &mut doc.params {
            let value = field.value.take();
            field.value = value.map(|value| self.variables.hide(&field.name, &value));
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
                self.note_here("đăng nhập Kerberos chưa có, request dùng NTLM");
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

    fn body(&mut self, element: &Element, doc: &mut RequestDoc, arguments: Vec<Argument>) {
        let is_raw = flag(element, "HTTPSampler.postBodyRaw");
        let files = items(element, "HTTPsampler.Files", "HTTPFileArgs.files");
        let has_body = !["GET", "HEAD", "DELETE", "OPTIONS"].contains(&doc.method.as_str());
        if is_raw {
            let text: String = arguments.into_iter().map(|one| one.value).collect();
            if !text.is_empty() {
                doc.body = raw_body(text, &doc.headers);
            }
            return;
        }
        let fields: Vec<Field> = arguments
            .into_iter()
            .map(|one| Field {
                value: (one.use_equals || !one.value.is_empty()).then_some(one.value),
                name: one.name,
                ..Field::default()
            })
            .collect();
        if !has_body {
            doc.params.extend(fields);
            return;
        }
        let files: Vec<(String, String, String)> = files
            .into_iter()
            .map(|one| {
                (
                    expand(&prop(one, "File.paramname"), &mut self.found),
                    expand(&prop(one, "File.path"), &mut self.found),
                    prop(one, "File.mimetype"),
                )
            })
            .filter(|(_, path, _)| !path.is_empty())
            .collect();
        if let [(name, path, _)] = &files[..]
            && name.is_empty()
            && fields.is_empty()
        {
            doc.body = BodyDoc {
                kind: BodyKind::File,
                file: path.clone(),
                ..BodyDoc::default()
            };
        } else if flag(element, "HTTPSampler.DO_MULTIPART_POST") || !files.is_empty() {
            let text = fields.into_iter().map(|field| PartDoc {
                name: field.name,
                value: field.value.unwrap_or_default(),
                ..PartDoc::default()
            });
            let files = files.into_iter().map(|(name, path, media)| PartDoc {
                name,
                kind: PartKind::File,
                files: vec![path],
                content_type: media,
                ..PartDoc::default()
            });
            doc.body = BodyDoc {
                kind: BodyKind::Multipart,
                parts: text.chain(files).collect(),
                ..BodyDoc::default()
            };
        } else if !fields.is_empty() {
            doc.body = BodyDoc {
                kind: BodyKind::Form,
                form: fields,
                ..BodyDoc::default()
            };
        }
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
        // Không có máy chủ thì người dùng điền vào biến `baseUrl`.
        "" => format!("{{{{host}}}}{slash}{path}"),
        domain => format!("{protocol}://{domain}{port}{slash}{path}"),
    }
}

/// Kiểu của body viết sẵn theo header `Content-Type`, không có thì đoán theo chữ đầu.
fn raw_body(text: String, headers: &[Field]) -> BodyDoc {
    let declared = headers
        .iter()
        .find(|one| one.name.eq_ignore_ascii_case("content-type"))
        .and_then(|one| one.value.as_deref())
        .unwrap_or_default();
    let start = text.trim_start();
    let kind = if declared.contains("json") || declared.is_empty() && start.starts_with(['{', '['])
    {
        BodyKind::Json
    } else if declared.contains("xml") || declared.is_empty() && start.starts_with('<') {
        BodyKind::Xml
    } else {
        BodyKind::Text
    };
    BodyDoc {
        kind,
        text: text.replace("\r\n", "\n").replace('\r', "\n"),
        ..BodyDoc::default()
    }
}
