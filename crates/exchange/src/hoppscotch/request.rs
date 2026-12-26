use s1post_store::{
    AuthDoc, BodyDoc, BodyKind, ExampleDoc, ExampleRequest, ExampleResponse, Field, PartDoc,
    PartKind, RequestDoc, Scripts, new_id,
};
use serde_json::Value;

use super::legacy;
use crate::{
    Bundle,
    foreign::{self, field_of, list_of, no_auth, quote},
    script::{Dialect, translate_scripts},
};

/// `<<tên>>` thành `{{tên}}`.
pub(super) fn variables_in(text: &str) -> String {
    foreign::rewrite(text, "<<", ">>", &mut |name| {
        let name = name.trim();
        (!name.is_empty() && !name.contains(['<', '{', '}'])).then(|| format!("{{{{{name}}}}}"))
    })
}

/// `None` khi mục này không phải một request.
pub(super) fn read(raw: &Value, at: &str, bundle: &mut Bundle) -> Option<RequestDoc> {
    let upgraded = legacy::upgrade(raw);
    let raw = upgraded.as_ref().unwrap_or(raw);
    let is_graphql = raw.get("query").is_some() && raw.get("endpoint").is_none();
    let url = raw
        .get(if is_graphql { "url" } else { "endpoint" })?
        .as_str()?;
    let method = if is_graphql {
        "POST".to_owned()
    } else {
        field_of(raw, "method")
    };
    let mut doc = foreign::request_to(&field_of(raw, "name"), &method, url);
    doc.params.extend(fields(raw, "params"));
    doc.headers = fields(raw, "headers");
    doc.description = field_of(raw, "description");
    doc.auth = auth(&raw["auth"], at, bundle);
    doc.body = match is_graphql {
        true => BodyDoc {
            kind: BodyKind::GraphQl,
            query: field_of(raw, "query"),
            variables: field_of(raw, "variables"),
            ..BodyDoc::default()
        },
        false => body(&raw["body"], at, bundle),
    };
    doc.scripts = scripts(raw);
    translate_scripts(&mut doc.scripts, Dialect::Hoppscotch, at, bundle);
    request_variables(raw, &mut doc);
    doc.examples = raw["responses"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(name, response)| example(name, response))
        .collect();
    Some(doc)
}

pub(super) fn scripts(value: &Value) -> Scripts {
    // Bản mới mở đầu script bằng `export {};` để trình soạn hiểu kiểu.
    let read = |key: &str| {
        let text = field_of(value, key);
        let rest = text.trim_start();
        rest.strip_prefix("export {};")
            .map_or(text.clone(), |rest| rest.trim_start().to_owned())
    };
    Scripts {
        before_request: read("preRequestScript"),
        after_response: read("testScript"),
    }
}

/// Bảng `[{key, value, active, description}]`.
pub(super) fn fields(value: &Value, key: &str) -> Vec<Field> {
    list_of(value, key)
        .iter()
        .map(|row| Field {
            name: field_of(row, "key"),
            value: Some(field_of(row, "value")),
            description: field_of(row, "description"),
            enabled: row["active"] != Value::Bool(false),
        })
        .filter(|field| !field.name.is_empty())
        .collect()
}

/// Biến của riêng request: chỗ đứng làm một đoạn đường dẫn thì thành tham số đường dẫn, chỗ khác thì
/// đặt biến ngay trước khi gửi.
fn request_variables(raw: &Value, doc: &mut RequestDoc) {
    let mut lines = vec![];
    for variable in fields(raw, "requestVariables") {
        if !variable.enabled {
            continue;
        }
        let token = format!("<<{}>>", variable.name);
        let segments: Vec<&str> = doc.url.split('/').collect();
        if segments.contains(&token.as_str()) {
            let name = format!(":{}", variable.name);
            doc.url = segments
                .iter()
                .map(|part| if *part == token { name.as_str() } else { part })
                .collect::<Vec<_>>()
                .join("/");
            doc.path_params.push(variable.clone());
        }
        let used = serde_json::to_string(&(&doc.url, &doc.params, &doc.headers, &doc.body))
            .is_ok_and(|text| text.contains(&token));
        if used {
            let value = variables_in(variable.value.as_deref().unwrap_or_default());
            let value = match value.contains("{{") {
                true => format!("pm.variables.replaceIn({})", quote(&value)),
                false => quote(&value),
            };
            lines.push(format!(
                "pm.variables.set({}, {value});",
                quote(&variable.name)
            ));
        }
    }
    if !lines.is_empty() {
        if !doc.scripts.before_request.is_empty() {
            lines.push(doc.scripts.before_request.clone());
        }
        doc.scripts.before_request = lines.join("\n");
    }
}

/// `None` là lấy của cấp cha.
pub(super) fn auth(value: &Value, at: &str, bundle: &mut Bundle) -> Option<AuthDoc> {
    let kind = field_of(value, "authType");
    if matches!(kind.as_str(), "" | "inherit") {
        return None;
    }
    if value["authActive"] == Value::Bool(false) {
        return no_auth();
    }
    let get = |key: &str| field_of(value, key);
    let place = match get("addTo").to_ascii_uppercase().as_str() {
        "QUERY_PARAMS" | "QUERY PARAMS" | "QUERY" => "queryParams",
        _ => "header",
    };
    let found = match kind.as_str() {
        "none" => foreign::auth("none", []),
        "basic" | "digest" => foreign::auth(
            &kind,
            [("username", get("username")), ("password", get("password"))],
        ),
        "bearer" => foreign::auth("bearer", [("token", get("token"))]),
        "api-key" => foreign::auth(
            "apikey",
            [
                ("key", get("key")),
                ("value", get("value")),
                (
                    "in",
                    if place == "header" { "header" } else { "query" }.to_owned(),
                ),
            ],
        ),
        "oauth-2" => oauth2(value, place),
        "aws-signature" => {
            let mut doc = foreign::auth(
                "awsv4",
                [
                    ("accessKey", get("accessKey")),
                    ("secretKey", get("secretKey")),
                    ("sessionToken", get("serviceToken")),
                    ("region", get("region")),
                    ("service", get("serviceName")),
                ],
            );
            if place == "queryParams" {
                doc.params.insert("addAuthDataToQuery".into(), true.into());
            }
            doc
        }
        "hawk" => foreign::auth(
            "hawk",
            [
                ("authId", get("authId")),
                ("authKey", get("authKey")),
                ("algorithm", get("algorithm")),
                ("user", get("user")),
                ("nonce", get("nonce")),
                ("extraData", get("ext")),
                ("app", get("app")),
                ("delegation", get("dlg")),
                ("timestamp", get("timestamp")),
            ],
        ),
        "akamai-eg" => foreign::auth(
            "edgegrid",
            [
                ("accessToken", get("accessToken")),
                ("clientToken", get("clientToken")),
                ("clientSecret", get("clientSecret")),
                ("nonce", get("nonce")),
                ("timestamp", get("timestamp")),
                ("baseURL", get("host")),
                ("headersToSign", get("headersToSign")),
            ],
        ),
        "jwt" => {
            let mut doc = foreign::auth(
                "jwt",
                [
                    ("algorithm", get("algorithm")),
                    ("secret", get("secret")),
                    ("privateKey", get("privateKey")),
                    ("payload", get("payload")),
                    ("header", get("jwtHeaders")),
                    ("headerPrefix", get("headerPrefix").trim().to_owned()),
                    ("queryParamKey", get("paramName")),
                    ("addTokenTo", place.to_owned()),
                ],
            );
            if value["isSecretBase64Encoded"] == Value::Bool(true) {
                doc.params
                    .insert("isSecretBase64Encoded".into(), true.into());
            }
            doc
        }
        other => {
            bundle.note(
                at,
                format!("chưa có kiểu xác thực {other}, hãy chọn lại ở tab Xác thực"),
            );
            return no_auth();
        }
    };
    Some(found)
}

fn oauth2(value: &Value, place: &str) -> AuthDoc {
    // Đời đầu ghi các ô ngay trong mục xác thực, đời sau gom vào `grantTypeInfo`.
    let info = value.get("grantTypeInfo").unwrap_or(value);
    let get = |key: &str| field_of(info, key);
    let first = |keys: [&str; 2]| {
        let found = keys
            .iter()
            .map(|key| get(key))
            .find(|text| !text.is_empty());
        found.unwrap_or_default()
    };
    let grant = match get("grantType").as_str() {
        "CLIENT_CREDENTIALS" => "client_credentials",
        "PASSWORD" => "password_credentials",
        "IMPLICIT" => "implicit",
        _ if info["isPKCE"] == Value::Bool(true) => "authorization_code_with_pkce",
        _ => "authorization_code",
    };
    let client = match get("clientAuthentication").as_str() {
        "IN_BODY" => "body",
        _ => "header",
    };
    // Hai cách không cần người đăng nhập gửi thẳng tới `authEndpoint` để lấy token.
    let direct = matches!(grant, "client_credentials" | "password_credentials");
    let (login, token) = match direct {
        true => (String::new(), first(["tokenEndpoint", "authEndpoint"])),
        false => (
            first(["authEndpoint", "authURL"]),
            first(["tokenEndpoint", "accessTokenURL"]),
        ),
    };
    let mut auth = foreign::auth(
        "oauth2",
        [
            ("grant_type", grant.to_owned()),
            ("authUrl", login),
            ("accessTokenUrl", token),
            ("clientId", get("clientID")),
            ("clientSecret", get("clientSecret")),
            ("scope", first(["scopes", "scope"])),
            ("username", get("username")),
            ("password", get("password")),
            ("challengeAlgorithm", get("codeVerifierMethod")),
            ("accessToken", get("token")),
            ("client_authentication", client.to_owned()),
            ("addTokenTo", place.to_owned()),
        ],
    );
    for name in [
        "authRequestParams",
        "tokenRequestParams",
        "refreshRequestParams",
    ] {
        let rows: Vec<Value> = list_of(info, name).iter().filter_map(extra).collect();
        if !rows.is_empty() {
            auth.params.insert(name.to_owned(), Value::Array(rows));
        }
    }
    auth
}

/// Một tham số thêm vào lời xin token.
fn extra(row: &Value) -> Option<Value> {
    let key = field_of(row, "key");
    if key.is_empty() {
        return None;
    }
    let mut extra = serde_json::json!({
        "key": key,
        "value": field_of(row, "value"),
        "enabled": row["active"] != Value::Bool(false),
    });
    let place = match field_of(row, "sendIn").as_str() {
        "headers" => "request_header",
        "url" => "request_url",
        "body" => "request_body",
        _ => return Some(extra),
    };
    extra["send_as"] = place.into();
    Some(extra)
}

fn body(value: &Value, at: &str, bundle: &mut Bundle) -> BodyDoc {
    let mime = field_of(value, "contentType");
    let body = &value["body"];
    match mime.as_str() {
        "" => BodyDoc::default(),
        "multipart/form-data" => {
            let parts: Vec<PartDoc> = list_of(value, "body").iter().map(part).collect();
            if parts.iter().any(|one| one.kind == PartKind::File) {
                bundle.note(
                    at,
                    "Hoppscotch không xuất file đính kèm, hãy chọn lại file trước khi gửi",
                );
            }
            BodyDoc {
                kind: BodyKind::Multipart,
                parts,
                ..BodyDoc::default()
            }
        }
        "application/x-www-form-urlencoded" => BodyDoc {
            kind: BodyKind::Form,
            form: form_lines(body.as_str().unwrap_or_default()),
            ..BodyDoc::default()
        },
        "application/octet-stream" => {
            bundle.note(
                at,
                "Hoppscotch không xuất file làm body, hãy chọn lại file trước khi gửi",
            );
            BodyDoc {
                kind: BodyKind::File,
                ..BodyDoc::default()
            }
        }
        mime => BodyDoc {
            kind: foreign::text_kind(mime),
            text: foreign::text_of(body),
            ..BodyDoc::default()
        },
    }
}

/// Form được ghi mỗi dòng một cặp `khóa: giá trị`, dòng tắt bắt đầu bằng `#`.
fn form_lines(text: &str) -> Vec<Field> {
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let line = line.trim_start();
            let (enabled, line) = match line.strip_prefix('#') {
                Some(rest) => (false, rest.trim_start()),
                None => (true, line),
            };
            let (name, value) = line.split_once(':').unwrap_or((line, ""));
            Field {
                enabled,
                ..Field::new(name.trim(), value.trim_start())
            }
        })
        .collect()
}

fn part(row: &Value) -> PartDoc {
    let is_file = row["isFile"] == Value::Bool(true);
    PartDoc {
        name: field_of(row, "key"),
        kind: match is_file {
            true => PartKind::File,
            false => PartKind::Text,
        },
        value: field_of(row, "value"),
        content_type: field_of(row, "contentType"),
        enabled: row["active"] != Value::Bool(false),
        ..PartDoc::default()
    }
}

fn example(name: &str, response: &Value) -> ExampleDoc {
    let sent = &response["originalRequest"];
    let request = sent.is_object().then(|| {
        let (url, params) = foreign::split_url(&variables_in(&field_of(sent, "endpoint")));
        ExampleRequest {
            method: field_of(sent, "method"),
            url,
            params: params.into_iter().chain(fields(sent, "params")).collect(),
            headers: fields(sent, "headers"),
            ..ExampleRequest::default()
        }
    });
    let code = response["code"].as_u64().unwrap_or(0);
    ExampleDoc {
        id: new_id(),
        name: name.to_owned(),
        request,
        response: ExampleResponse {
            status: u16::try_from(code).unwrap_or(0),
            reason: field_of(response, "status"),
            headers: fields(response, "headers")
                .into_iter()
                .map(|field| Field {
                    enabled: true,
                    ..field
                })
                .collect(),
            body: field_of(response, "body"),
            ..ExampleResponse::default()
        },
        ..ExampleDoc::default()
    }
}
