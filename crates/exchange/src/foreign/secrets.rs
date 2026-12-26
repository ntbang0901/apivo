//! File của workspace có thể lên Git, còn traffic bắt được hay lệnh viết tay thì hay mang token thật.
//! Giá trị bí mật chuyển thành biến bí mật của collection, chỗ cũ chỉ còn tên biến.

use std::collections::{BTreeSet, HashMap};

use s1post_store::{AuthDoc, Doc, ExampleDoc, Field, RequestDoc, Tree, VariableDoc};
use serde_json::Value;

use super::{each_doc, each_text};
use crate::{Bundle, looks_secret};

/// Ngắn hơn mức này thì một giá trị dễ trùng với chữ bình thường, nên chỉ thay đúng ô chứa nó.
const DISTINCT: usize = 8;

/// Đứng thay một bí mật chỉ thấy trong response đã lưu, thứ không cần biến nào.
const HIDDEN: &str = "[đã giấu]";

/// Cách ghi đứng trước phần bí mật của `Authorization`.
const SCHEMES: [&str; 5] = ["Bearer", "Basic", "Token", "ApiKey", "Digest"];

/// Tham số xác thực chứa mật khẩu hay khóa.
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

#[derive(Default)]
struct Vault {
    /// Giá trị và biến giữ nó.
    known: Vec<(String, String)>,
    taken: BTreeSet<String>,
    added: Vec<(String, String)>,
}

impl Vault {
    /// Chữ đứng thay `value`. `None` khi ô trống hoặc đã là `{{biến}}`.
    fn keep(&mut self, value: &str, name: &str) -> Option<String> {
        if value.trim().is_empty() || value.contains("{{") {
            return None;
        }
        let found = self.known.iter().find(|(known, _)| known == value);
        let name = match found {
            Some((_, name)) => name.clone(),
            None => {
                let name = self.free(name);
                self.known.push((value.to_owned(), name.clone()));
                self.added.push((name.clone(), value.to_owned()));
                name
            }
        };
        Some(format!("{{{{{name}}}}}"))
    }

    fn free(&mut self, wanted: &str) -> String {
        let numbered = (2..).map(|count| format!("{wanted}{count}"));
        let mut names = std::iter::once(wanted.to_owned()).chain(numbered);
        let name = names.find(|name| !self.taken.contains(name));
        let name = name.unwrap_or_else(|| wanted.to_owned());
        self.taken.insert(name.clone());
        name
    }

    fn replace(&mut self, value: &mut String, name: &str) {
        if let Some(new) = self.keep(value, name) {
            *value = new;
        }
    }

    /// Thay mọi chỗ còn lại đang chép nguyên một bí mật đã biết.
    fn scrub(&self, text: &mut String) {
        for (value, name) in &self.known {
            if value.len() >= DISTINCT && text.contains(value.as_str()) {
                *text = text.replace(value.as_str(), &format!("{{{{{name}}}}}"));
            }
        }
    }
}

/// Giấu mọi bí mật của một collection. `environments` là những môi trường đọc cùng nguồn: giá trị bí
/// mật của chúng cũng không được chép lại trong request.
pub(crate) fn hide_secrets(tree: &mut Tree, bundle: &mut Bundle) {
    let mut vault = Vault::default();
    let secrets = |variables: &[VariableDoc], vault: &mut Vault| {
        for variable in variables {
            vault.taken.insert(variable.name.clone());
            if let Some(Value::String(value)) = &variable.value
                && variable.secret
                && !value.is_empty()
            {
                vault.known.push((value.clone(), variable.name.clone()));
            }
        }
    };
    if let Doc::Collection(doc) = tree.doc.as_ref() {
        secrets(&doc.variables, &mut vault);
    }
    for environment in &bundle.environments {
        secrets(&environment.variables, &mut vault);
    }
    each_doc(tree, &mut |_, doc| match doc {
        Doc::Collection(doc) => {
            headers(&mut doc.headers, &mut vault);
            auth(doc.auth.as_mut(), &mut vault);
        }
        Doc::Folder(doc) => {
            headers(&mut doc.headers, &mut vault);
            auth(doc.auth.as_mut(), &mut vault);
        }
        Doc::Request(doc) => request(doc, &mut vault),
        Doc::Environment(_) => {}
    });
    each_doc(tree, &mut |_, doc| {
        let own_variables = matches!(doc, Doc::Collection(_));
        if !own_variables {
            each_text(doc, &mut |text| vault.scrub(text));
        }
        match doc {
            Doc::Collection(doc) => {
                vault.scrub(&mut doc.description);
                vault.scrub(&mut doc.scripts.before_request);
                vault.scrub(&mut doc.scripts.after_response);
            }
            Doc::Folder(doc) => {
                vault.scrub(&mut doc.description);
                vault.scrub(&mut doc.scripts.before_request);
                vault.scrub(&mut doc.scripts.after_response);
            }
            Doc::Request(doc) => {
                vault.scrub(&mut doc.description);
                vault.scrub(&mut doc.scripts.before_request);
                vault.scrub(&mut doc.scripts.after_response);
                for example in &mut doc.examples {
                    scrub_example(example, &vault);
                }
            }
            Doc::Environment(_) => {}
        }
    });
    add_to_collection(tree, bundle, vault);
}

fn add_to_collection(tree: &mut Tree, bundle: &mut Bundle, vault: Vault) {
    if vault.added.is_empty() {
        return;
    }
    let names: Vec<&str> = vault.added.iter().map(|(name, _)| name.as_str()).collect();
    bundle.note(
        tree.doc.name(),
        format!(
            "{} giá trị bí mật viết thẳng (token, cookie, mật khẩu) đã chuyển vào biến bí mật của \
             collection: {}. File của workspace không chứa chúng",
            names.len(),
            names.join(", ")
        ),
    );
    if let Doc::Collection(doc) = std::sync::Arc::make_mut(&mut tree.doc) {
        doc.variables
            .extend(vault.added.into_iter().map(|(name, value)| VariableDoc {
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
        json_text(&mut body.text, &mut |key, value| {
            vault.keep(value, &variable_name(key))
        });
        json_text(&mut body.variables, &mut |key, value| {
            vault.keep(value, &variable_name(key))
        });
    }
    for example in &mut doc.examples {
        if let Some(sent) = &mut example.request {
            headers(&mut sent.headers, vault);
            named(&mut sent.params, vault);
            named(&mut sent.body.form, vault);
            url_password(&mut sent.url, vault);
            for text in [&mut sent.body.text, &mut sent.body.variables] {
                json_text(text, &mut |key, value| {
                    vault.keep(value, &variable_name(key))
                });
            }
        }
    }
}

/// Response là tài liệu để xem lại, nên bí mật trong đó chỉ cần che, không cần thành biến.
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
        }
    }
    if !response.base64 {
        vault.scrub(&mut response.body);
        json_text(&mut response.body, &mut |_, _| Some(HIDDEN.to_owned()));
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

/// Giữ tên và thuộc tính của cookie, che giá trị.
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

/// Tên biến cho giá trị của một header bí mật, `None` khi header không mang bí mật.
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
        // Header tự đặt tên như `token` cũng mang khóa thật.
        let named = secret_header(&header.name).map(str::to_owned);
        let Some(name) = named
            .or_else(|| looks_secret(&header.name, value).then(|| variable_name(&header.name)))
        else {
            continue;
        };
        let name = name.as_str();
        // `Bearer abc` thì chỉ `abc` là bí mật, giữ chữ đứng trước để request còn đọc được.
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
        let Value::String(value) = value else {
            continue;
        };
        // Với API key, `key` là tên header còn `value` mới là khóa.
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

/// `client_secret` thành `client_secret`, `X-Api Key` thành `X_Api_Key`.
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

/// Thay giá trị của mọi khóa có tên giống bí mật trong một đoạn JSON, không viết lại phần còn lại.
fn json_text(text: &mut String, change: &mut dyn FnMut(&str, &str) -> Option<String>) {
    // Dựng cả cây JSON của một body lớn chỉ để thấy không có gì thì quá chậm. Tên bí mật nào mà
    // `looks_secret` nhận cũng chứa một trong những mảnh này.
    const PIECES: [&str; 14] = [
        "oken",
        "OKEN",
        "ecret",
        "ECRET",
        "ey",
        "EY",
        "ass",
        "ASS",
        "wd",
        "WD",
        "redential",
        "REDENTIAL",
        "wt",
        "WT",
    ];
    let trimmed = text.trim_start();
    if !trimmed.starts_with(['{', '[']) || !PIECES.iter().any(|piece| trimmed.contains(piece)) {
        return;
    }
    let Ok(value) = serde_json::from_str::<Value>(trimmed) else {
        return;
    };
    let mut found = vec![];
    let mut stack = vec![&value];
    while let Some(value) = stack.pop() {
        match value {
            Value::Object(map) => {
                for (key, value) in map {
                    match value {
                        Value::String(secret) if looks_secret(key, "") => {
                            found.push((key.clone(), secret.clone()));
                        }
                        _ => stack.push(value),
                    }
                }
            }
            Value::Array(list) => stack.extend(list),
            _ => {}
        }
    }
    let mut changes = HashMap::new();
    for (key, secret) in found {
        // `token_type: "Bearer"` có chữ `token` trong tên mà không phải bí mật. Mật khẩu thì ngắn vẫn là
        // mật khẩu.
        let is_password = ["pass", "pwd"]
            .iter()
            .any(|word| key.to_ascii_lowercase().contains(word));
        if secret.is_empty() || secret.len() < DISTINCT && !is_password || secret.contains("{{") {
            continue;
        }
        if let Some(new) = change(&key, &secret) {
            changes.insert(secret, Value::String(new).to_string());
        }
    }
    if !changes.is_empty() {
        replace_strings(text, &changes);
    }
}

/// Thay những chuỗi của một đoạn JSON đúng cú pháp theo giá trị sau khi giải mã, vì `\/` hay `\u…` làm
/// chữ trong file khác với giá trị.
fn replace_strings(text: &mut String, changes: &HashMap<String, String>) {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let (mut copied, mut at) = (0, 0);
    while let Some(open) = text[at..].find('"').map(|found| at + found) {
        let mut close = open + 1;
        while close < bytes.len() && bytes[close] != b'"' {
            close += if bytes[close] == b'\\' { 2 } else { 1 };
        }
        let Some(literal) = text.get(open..=close) else {
            break;
        };
        let new = match literal.contains('\\') {
            true => serde_json::from_str::<String>(literal)
                .ok()
                .and_then(|value| changes.get(&value)),
            false => changes.get(&literal[1..literal.len() - 1]),
        };
        if let Some(new) = new {
            out.push_str(&text[copied..open]);
            out.push_str(new);
            copied = close + 1;
        }
        at = close + 1;
    }
    out.push_str(&text[copied..]);
    *text = out;
}
