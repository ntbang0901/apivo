//! Những nguồn cho biết một giá trị là bí mật.

use base64::{Engine, prelude::BASE64_STANDARD};
use s1post_core::{Auth, Headers, Hop, Part, Scopes, Variable, value_to_text};
use s1post_model::{Collection, FormContent, Node, RequestDef};

use super::{
    Redactor, SHORTEST,
    fields::{self, looks_random, scheme_length},
    names,
};
use crate::variables;

/// Body lớn hơn thế này thường là dữ liệu chứ không phải câu trả lời của trang đăng nhập.
const LARGEST_BODY: usize = 256 * 1024;

impl Redactor {
    /// Nhớ giá trị của các biến bí mật.
    ///
    /// Biến thường cũng tính nếu tên của nó cho thấy đó là bí mật, vì ít người đổi kiểu của biến.
    pub fn learn(&mut self, scopes: &Scopes) {
        for variable in all(scopes) {
            self.learn_variable(variable);
        }
    }

    pub fn learn_variable(&mut self, variable: &Variable) {
        if variable.value.is_null() {
            return;
        }
        let value = variables::text(&variable.value);
        let declared = variable.kind.as_deref() == Some("secret");
        if declared
            || self.is_secret(&variable.key) && is_hard_to_guess(&value)
            || self.logins.contains(&variable.key) && is_key_like(&value)
        {
            self.hide(&value);
        } else if value.contains("://") {
            self.learn_text(&value);
        }
    }

    /// Tên các biến bí mật có giá trị quá ngắn nên không che được.
    pub fn too_short(scopes: &Scopes) -> Vec<&str> {
        let short = |variable: &&Variable| {
            let length = variables::text(&variable.value).chars().count();
            variable.kind.as_deref() == Some("secret")
                && !variable.value.is_null()
                && (1..SHORTEST).contains(&length)
        };
        all(scopes).filter(short).map(|v| v.key.as_str()).collect()
    }

    /// Nhớ những gì collection viết thẳng vào chỗ đăng nhập, và tên các biến đứng ở những chỗ đó.
    pub fn learn_collection(&mut self, collection: &Collection) {
        collection
            .auth
            .iter()
            .for_each(|auth| self.learn_auth(auth));
        let mut nodes: Vec<&Node> = collection.nodes.iter().collect();
        while let Some(node) = nodes.pop() {
            match node {
                Node::Folder(folder) => {
                    folder.auth.iter().for_each(|auth| self.learn_auth(auth));
                    nodes.extend(&folder.nodes);
                }
                Node::Item(item) => self.learn_request(&item.request),
            }
        }
    }

    fn learn_request(&mut self, request: &RequestDef) {
        request.auth.iter().for_each(|auth| self.learn_auth(auth));
        for header in &request.headers {
            self.learn_field(&header.key, header.value.as_deref().unwrap_or_default());
        }
        self.learn_text(&request.url.text());
        let Some(body) = &request.body else { return };
        for field in &body.urlencoded {
            self.learn_field(&field.key, field.value.as_deref().unwrap_or_default());
        }
        for part in &body.formdata {
            if let FormContent::Text(value) = &part.content {
                self.learn_field(&part.key, value);
            }
        }
        body.raw.iter().for_each(|text| self.learn_text(text));
        let graphql = body.graphql.as_ref();
        if let Some(variables) = graphql.and_then(|graphql| graphql.variables.as_ref()) {
            self.learn_text(&value_to_text(variables));
        }
    }

    /// Nhớ thông tin đăng nhập, còn nguyên biến hay đã thay biến.
    ///
    /// Tên ô mà nó thêm vào request cũng phải nhớ, vì người dùng đặt tên đó tùy ý.
    pub fn learn_auth(&mut self, auth: &Auth) {
        let placed_at = match auth.kind.as_str() {
            "apikey" => auth.text("key"),
            "jwt" => auth.text("queryParamKey"),
            _ => None,
        };
        self.names.extend(
            placed_at
                .filter(|name| !name.is_empty())
                .map(|name| name.to_lowercase()),
        );
        for (name, value) in &auth.params {
            let is_secret = match auth.kind.as_str() {
                "apikey" => name == "value",
                _ => names::is_key(name),
            };
            if is_secret {
                let value = value_to_text(value);
                self.learn_value(&value, is_key_like);
            }
        }
        if auth.kind == "basic" {
            let [user, password] = ["username", "password"].map(|name| auth.text(name));
            let login = [user.unwrap_or_default(), password.unwrap_or_default()].join(":");
            if login.len() > 1 && !login.contains("{{") {
                self.hide(&BASE64_STANDARD.encode(login));
            }
        }
    }

    /// Nhớ những gì vừa gửi đi và nhận về ở chỗ có tên nhạy cảm, để server hay script nhắc lại ở
    /// chỗ khác thì vẫn che được.
    pub fn learn_hop(&mut self, hop: &Hop) {
        self.learn_headers(&hop.request.headers);
        self.learn_text(&hop.request.url.to_string());
        for part in hop.request.body.parts() {
            if let Part::Bytes(bytes) = part {
                self.learn_bytes(bytes);
            }
        }
        if let Some(response) = &hop.response {
            self.learn_headers(&response.headers);
            self.learn_bytes(&response.body);
        }
    }

    fn learn_headers(&mut self, headers: &Headers) {
        for header in headers.iter() {
            let name = header.name.to_ascii_lowercase();
            match name.as_str() {
                "cookie" => header
                    .value
                    .split(';')
                    .for_each(|cookie| self.learn_cookie(cookie)),
                "set-cookie" => {
                    self.learn_cookie(header.value.split(';').next().unwrap_or_default());
                }
                _ => self.learn_field(&header.name, &header.value),
            }
        }
    }

    fn learn_cookie(&mut self, cookie: &str) {
        if let Some((_, value)) = cookie.split_once('=') {
            self.learn_value(value.trim(), looks_random);
        }
    }

    fn learn_field(&mut self, name: &str, value: &str) {
        if self.is_secret(name) {
            let value = &value[scheme_length(value)..];
            self.learn_value(value, is_hard_to_guess);
        } else {
            self.learn_text(value);
        }
    }

    fn learn_bytes(&mut self, body: &[u8]) {
        if body.len() <= LARGEST_BODY
            && let Ok(text) = std::str::from_utf8(body)
        {
            self.learn_text(text);
        }
    }

    fn learn_text(&mut self, text: &str) {
        let is_secret = |name: &str| self.is_secret(name);
        let mut spots = fields::in_text(text, &is_secret);
        spots.extend(fields::in_form(text, &is_secret));
        spots.extend(fields::in_multipart(text, &is_secret));
        for (range, _) in spots {
            self.learn_value(&text[range], is_hard_to_guess);
        }
    }

    fn learn_value(&mut self, value: &str, is_secret: fn(&str) -> bool) {
        if value.contains("{{") {
            let variables = value.split("{{").skip(1);
            let names = variables.filter_map(|rest| Some(rest.split_once("}}")?.0.to_owned()));
            self.logins.extend(names);
        } else if fields::worth_hiding(value) && is_secret(value) {
            self.hide(value);
        }
    }
}

fn all(scopes: &Scopes) -> impl Iterator<Item = &Variable> {
    let scopes = [
        &scopes.local,
        &scopes.data,
        &scopes.environment,
        &scopes.collection,
        &scopes.globals,
    ];
    scopes.into_iter().flat_map(|scope| &scope.values)
}

/// Mật khẩu là một từ thông thường thì không che khắp nơi, vì từ đó còn xuất hiện ở nhiều chỗ khác.
fn is_hard_to_guess(value: &str) -> bool {
    let length = value.chars().count();
    let has_digit = value.contains(|c: char| c.is_ascii_digit());
    let mixes_case =
        value.chars().skip(1).any(char::is_uppercase) && value.contains(|c: char| c.is_lowercase());
    length >= 8 && (has_digit || mixes_case) || length >= 16
}

/// Dành cho giá trị chắc chắn dùng để đăng nhập.
fn is_key_like(value: &str) -> bool {
    let has_digit = value.contains(|c: char| c.is_ascii_digit());
    is_hard_to_guess(value) || has_digit && value.chars().count() >= SHORTEST
}
