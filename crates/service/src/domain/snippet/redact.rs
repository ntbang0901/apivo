use std::collections::HashSet;

use s1post_core::value_to_text;
use s1post_exchange::snippet::{PartContent, SnippetBody, SnippetPart, SnippetRequest};
use s1post_model::{FormContent, Param, RequestDef, substitute};
use s1post_runner::{MASK, Redactor};

use super::marks::Marks;

/// Giá trị thử, đủ dài để không bị coi là ô trống.
const PROBE: &str = "chu thu";

/// Tên các biến nằm trong những ô mà tên ô cho thấy đó là bí mật, như header `Authorization` hay tham số
/// `api_key`. Giữ tên của chúng thì người đọc còn biết điền gì vào.
pub(super) fn sensitive_variables(def: &RequestDef, names: &mut HashSet<String>) {
    let rules = Redactor::new();
    let mut found = vec![];
    let mut take = |params: &[Param], hides: &dyn Fn(&str) -> bool| {
        for param in params.iter().filter(|param| hides(&param.key)) {
            let value = param.value.as_deref().unwrap_or_default();
            substitute(value, &|_: &str| None, &mut found);
        }
    };
    let field = |name: &str| is_sensitive(&rules, name);
    take(&def.headers, &field);
    take(&def.url.query, &field);
    let Some(body) = &def.body else {
        names.extend(found);
        return;
    };
    take(&body.urlencoded, &field);
    for part in &body.formdata {
        if let FormContent::Text(value) = &part.content
            && field(&part.key)
        {
            substitute(value, &|_: &str| None, &mut found);
        }
    }
    let variables = body.graphql.as_ref().and_then(|own| own.variables.as_ref());
    for text in body.raw.iter().cloned().chain(variables.map(value_to_text)) {
        sensitive_in_text(&text, &rules, &mut found);
    }
    names.extend(found);
}

/// Giá trị gõ vào ô tên này sẽ bị che.
fn is_sensitive(rules: &Redactor, name: &str) -> bool {
    rules.field(name, PROBE).contains(MASK)
}

/// Đặt vào mỗi biến một dãy số riêng rồi che thử: dãy nào mất bớt thì biến đó nằm trong ô bí mật.
fn sensitive_in_text(text: &str, rules: &Redactor, found: &mut Vec<String>) {
    let mut names = vec![];
    substitute(text, &|_: &str| None, &mut names);
    let number = |at: usize| format!("7040{at:05}1");
    let place = |name: &str| names.iter().position(|own| own == name).map(number);
    let filled = substitute(text, &place, &mut vec![]);
    let cleaned = rules.body(&filled);
    let count = |text: &str, at: usize| text.matches(&number(at)).count();
    let hidden = (0..names.len()).filter(|at| count(&cleaned, *at) < count(&filled, *at));
    found.extend(hidden.map(|at| names[at].clone()));
}

/// Bước cuối trước khi viết code: đổi mã tạm thành `{{tên}}`, và che những giá trị nhạy cảm gõ thẳng.
pub(super) struct Cleaner<'a> {
    pub marks: &'a mut Marks,
    pub redactor: &'a Redactor,
    pub hides: bool,
    /// Đã che ít nhất một giá trị gõ thẳng.
    pub masked: bool,
}

impl Cleaner<'_> {
    pub fn request(&mut self, mut request: SnippetRequest) -> SnippetRequest {
        request.method = self.text(&request.method);
        request.url = self.with_rule(&request.url, |rules, url| rules.url(url));
        for (name, value) in &mut request.headers {
            *value = self.header(name, value);
            *name = self.text(name);
        }
        if let Some(login) = &mut request.login {
            for (_, value) in &mut login.params {
                *value = self.text(value);
            }
        }
        request.body = match request.body {
            SnippetBody::None => SnippetBody::None,
            SnippetBody::Text(text) => {
                SnippetBody::Text(self.with_rule(&text, |rules, text| rules.body(text)))
            }
            SnippetBody::Form(fields) => SnippetBody::Form(
                fields
                    .into_iter()
                    .map(|(name, value)| (self.text(&name), self.field(&name, &value)))
                    .collect(),
            ),
            SnippetBody::Multipart(parts) => {
                SnippetBody::Multipart(parts.into_iter().map(|part| self.part(part)).collect())
            }
            SnippetBody::File(path) => SnippetBody::File(self.text(&path)),
        };
        request
    }

    fn part(&mut self, part: SnippetPart) -> SnippetPart {
        SnippetPart {
            content: match part.content {
                PartContent::Text(text) => PartContent::Text(self.field(&part.name, &text)),
                PartContent::File {
                    path,
                    name,
                    guessed,
                } => PartContent::File {
                    path: self.text(&path),
                    name: self.text(&name),
                    guessed,
                },
            },
            name: self.text(&part.name),
            content_type: part.content_type.map(|kind| self.text(&kind)),
        }
    }

    /// Lưới cuối: giá trị bí mật mà người dùng gõ lại ở chỗ khác cũng bị che.
    pub fn text(&mut self, text: &str) -> String {
        if !self.hides {
            return self.marks.restore(text);
        }
        let known = self.redactor.known(text);
        self.masked |= known != text;
        self.marks.restore(&known)
    }

    /// Câu của engine, có thể kéo theo một đoạn của request.
    pub fn problem(&mut self, text: &str) -> String {
        self.with_rule(text, |rules, text| rules.text(text).into_owned())
    }

    fn with_rule(&mut self, text: &str, rule: impl Fn(&Redactor, &str) -> String) -> String {
        let text = self.text(text);
        if !self.hides {
            return text;
        }
        // Chỉ dùng luật theo tên ô. Các giá trị bí mật đã che xong ở trên, che lại nữa thì tên biến
        // trùng với giá trị bí mật cũng bị xóa.
        let cleaned = rule(&Redactor::new(), &text);
        self.masked |= cleaned != text;
        cleaned
    }

    fn field(&mut self, name: &str, value: &str) -> String {
        self.with_rule(value, |rules, value| rules.field(name, value))
    }

    fn header(&mut self, name: &str, value: &str) -> String {
        if !self.marks.is_in(value) {
            return self.field(name, value);
        }
        // Còn thấy được tên biến thì giữ, chỉ che phần chữ khó đoán gõ kèm.
        self.with_rule(value, |rules, value| {
            if is_sensitive(rules, name) {
                hide_literals(value)
            } else {
                value.to_owned()
            }
        })
    }
}

/// Che các từ dài có chữ số nằm ngoài `{{biến}}`, trừ từ đầu tiên vốn là tên kiểu xác thực.
fn hide_literals(value: &str) -> String {
    let first = value.find(' ').unwrap_or(0);
    let mut out = value[..first].to_owned();
    let mut word = String::new();
    let mut depth = 0_usize;
    for c in value[first..].chars().chain(['\0']) {
        if depth == 0 && (c.is_alphanumeric() || "-_.~+/".contains(c)) {
            word.push(c);
            continue;
        }
        let hard = word.chars().count() >= 8 && word.contains(|c: char| c.is_ascii_digit());
        out += if hard { MASK } else { &word };
        word.clear();
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        if c != '\0' {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_typed_part_of_a_header_is_hidden() {
        assert_eq!(
            hide_literals("Bearer {{token1234567}}"),
            "Bearer {{token1234567}}"
        );
        assert_eq!(
            hide_literals("sid={{sid}}; theme=dark"),
            "sid={{sid}}; theme=dark"
        );
        assert_eq!(
            hide_literals("AWS4-HMAC-SHA256 Credential={{key}}, Signature=0a1b2c3d4e"),
            "AWS4-HMAC-SHA256 Credential={{key}}, Signature=****"
        );
    }
}
