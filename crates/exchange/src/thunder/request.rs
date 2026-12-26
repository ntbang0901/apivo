use s1post_store::{AuthDoc, BodyDoc, BodyKind, Field, PartDoc, PartKind, RequestDoc, Scripts};
use serde_json::Value;

use super::tests_table;
use crate::{
    Bundle,
    foreign::{self, field_of, list_of, no_auth},
    script::{Dialect, translate_scripts},
};

/// Biến hệ thống `{{#guid}}` thành biến động cùng nghĩa.
pub(super) fn variables_in(text: &str) -> String {
    foreign::rewrite(text, "{{", "}}", &mut |inside| {
        let name = match inside.trim() {
            "#guid" => "$guid",
            "#number" => "$randomInt",
            "#email" => "$randomEmail",
            "#bool" => "$randomBoolean",
            "#name" => "$randomFullName",
            "#date" => "$isoTimestamp | date('XSSS')",
            "#dateISO" => "$isoTimestamp",
            _ => return None,
        };
        Some(format!("{{{{{name}}}}}"))
    })
}

/// Bảng `[{name, value, isDisabled}]`.
pub(super) fn rows(value: &Value, key: &str) -> Vec<Field> {
    list_of(value, key)
        .iter()
        .map(|row| Field {
            name: field_of(row, "name"),
            value: Some(field_of(row, "value")),
            enabled: row["isDisabled"] != Value::Bool(true),
            ..Field::default()
        })
        .filter(|field| !field.name.is_empty())
        .collect()
}

pub(super) fn read(raw: &Value, at: &str, bundle: &mut Bundle) -> Option<RequestDoc> {
    let url = raw.get("url")?.as_str()?;
    let mut doc = foreign::request_to(&field_of(raw, "name"), &field_of(raw, "method"), url);
    let params = list_of(raw, "params");
    if !params.is_empty() {
        let (path, query): (Vec<&Value>, Vec<&Value>) = params
            .iter()
            .partition(|row| row["isPath"] == Value::Bool(true));
        let table =
            |rows_of: Vec<&Value>| rows(&serde_json::json!({ "params": rows_of }), "params");
        // Bảng tham số đầy đủ hơn phần sau dấu `?`, vì có cả dòng đang tắt.
        if !query.is_empty() {
            doc.params = table(query);
        }
        doc.path_params = table(path);
    }
    doc.headers = rows(raw, "headers");
    doc.description = field_of(raw, "docs");
    doc.auth = auth(&raw["auth"], at, bundle);
    doc.body = body(&raw["body"]);
    doc.scripts = scripts(raw, at, bundle);
    tests_table::add(list_of(raw, "tests"), at, &mut doc.scripts, bundle);
    Some(doc)
}

/// Thunder Client đã đổi chỗ ghi script qua các đời, nên tìm ở mọi chỗ từng thấy.
pub(super) fn scripts(value: &Value, at: &str, bundle: &mut Bundle) -> Scripts {
    let code = |key: &str| {
        let holder = &value[key];
        match holder {
            Value::String(text) => text.clone(),
            _ => ["inlineScripts", "script"]
                .iter()
                .map(|name| match &holder[*name] {
                    Value::Array(lines) => lines
                        .iter()
                        .map(foreign::text_of)
                        .collect::<Vec<_>>()
                        .join("\n"),
                    value => foreign::text_of(value),
                })
                .find(|text| !text.is_empty())
                .unwrap_or_default(),
        }
    };
    let mut scripts = Scripts {
        before_request: code("preReq"),
        after_response: code("postReq"),
    };
    if !list_of(&value["preReq"], "runRequests").is_empty() {
        bundle.note(
            at,
            "“chạy request khác trước khi gửi” chưa chuyển được, hãy dùng {{$response(…)}} hoặc \
             pm.sendRequest",
        );
    }
    translate_scripts(&mut scripts, Dialect::Thunder, at, bundle);
    scripts
}

/// `None` là lấy của cấp cha.
pub(super) fn auth(value: &Value, at: &str, bundle: &mut Bundle) -> Option<AuthDoc> {
    let kind = field_of(value, "type");
    let found = match kind.as_str() {
        "" | "inherit" => return None,
        "none" => foreign::auth("none", []),
        "bearer" => {
            let token = field_of(value, "bearer");
            match field_of(value, "bearerPrefix").as_str() {
                "" | "Bearer" => foreign::auth("bearer", [("token", token)]),
                prefix => foreign::auth(
                    "apikey",
                    [
                        ("key", "Authorization".to_owned()),
                        ("value", format!("{prefix} {token}")),
                        ("in", "header".to_owned()),
                    ],
                ),
            }
        }
        "basic" | "digest" | "ntlm" => {
            let inner = &value[kind.as_str()];
            foreign::auth(
                &kind,
                [
                    ("username", field_of(inner, "username")),
                    ("password", field_of(inner, "password")),
                ],
            )
        }
        "aws" => {
            let get = |key: &str| field_of(&value["aws"], key);
            foreign::auth(
                "awsv4",
                [
                    ("accessKey", get("accessKey")),
                    ("secretKey", get("secretKey")),
                    ("sessionToken", get("sessionToken")),
                    ("region", get("region")),
                    ("service", get("service")),
                ],
            )
        }
        "oauth2" => {
            let get = |key: &str| field_of(&value["oauth2"], key);
            let grant = match get("grantType").as_str() {
                "password" => "password_credentials".to_owned(),
                "" => "client_credentials".to_owned(),
                other => other.to_owned(),
            };
            foreign::auth(
                "oauth2",
                [
                    ("grant_type", grant),
                    ("accessTokenUrl", get("tokenUrl")),
                    ("authUrl", get("authUrl")),
                    ("redirect_uri", get("callBackUrl")),
                    ("clientId", get("clientId")),
                    ("clientSecret", get("clientSecret")),
                    ("scope", get("scope")),
                    ("username", get("username")),
                    ("password", get("password")),
                    ("headerPrefix", get("headerPrefix")),
                    ("addTokenTo", "header".to_owned()),
                ],
            )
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

fn body(value: &Value) -> BodyDoc {
    let raw = |kind: BodyKind| BodyDoc {
        kind,
        text: field_of(value, "raw"),
        ..BodyDoc::default()
    };
    match field_of(value, "type").as_str() {
        "json" => raw(BodyKind::Json),
        "xml" => raw(BodyKind::Xml),
        "text" => raw(BodyKind::Text),
        "formencoded" => BodyDoc {
            kind: BodyKind::Form,
            form: rows(value, "form"),
            ..BodyDoc::default()
        },
        "formdata" => {
            let text = rows(value, "form").into_iter().map(|field| PartDoc {
                name: field.name,
                value: field.value.unwrap_or_default(),
                enabled: field.enabled,
                ..PartDoc::default()
            });
            let files = rows(value, "files").into_iter().map(|field| PartDoc {
                name: field.name,
                kind: PartKind::File,
                files: field
                    .value
                    .into_iter()
                    .filter(|file| !file.is_empty())
                    .collect(),
                enabled: field.enabled,
                ..PartDoc::default()
            });
            BodyDoc {
                kind: BodyKind::Multipart,
                parts: text.chain(files).collect(),
                ..BodyDoc::default()
            }
        }
        "graphql" => BodyDoc {
            kind: BodyKind::GraphQl,
            query: field_of(&value["graphql"], "query"),
            variables: field_of(&value["graphql"], "variables"),
            ..BodyDoc::default()
        },
        "binary" => BodyDoc {
            kind: BodyKind::File,
            file: field_of(value, "binary"),
            ..BodyDoc::default()
        },
        _ => BodyDoc::default(),
    }
}
