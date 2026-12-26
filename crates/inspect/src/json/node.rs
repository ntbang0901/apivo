use std::borrow::Cow;

use super::lexer::{Kind, Lexer};
use crate::Problem;

/// Một giá trị JSON kèm đúng đoạn chữ đã viết ra nó, nên số lớn và số lẻ không bị làm tròn.
#[derive(Clone, Debug, Default)]
pub struct Node<'a> {
    pub raw: &'a str,
    pub value: Value<'a>,
}

#[derive(Clone, Debug, Default)]
pub enum Value<'a> {
    #[default]
    Null,
    Bool(bool),
    Number,
    /// Số không có trong bản gốc, do biểu thức lọc tạo ra.
    Made(f64),
    Text(Cow<'a, str>),
    List(Vec<Node<'a>>),
    /// Khóa trùng tên được giữ cả hai.
    Object(Vec<(Cow<'a, str>, Node<'a>)>),
}

/// Thứ không ai viết bằng tay, và làm tràn stack khi duyệt đệ quy.
pub(crate) const DEEPEST: usize = 1000;

enum Open<'a> {
    List(Vec<Node<'a>>),
    Object(Vec<(Cow<'a, str>, Node<'a>)>, Option<Cow<'a, str>>),
}

/// Đọc JSON đúng chuẩn. Ghi chú, `{{biến}}` và nhiều giá trị nối nhau là lỗi ở đây.
pub fn parse(text: &str) -> Result<Node<'_>, Problem> {
    let mut lexer = Lexer::new(text);
    let mut stack: Vec<(usize, Open<'_>)> = vec![];
    let mut root = None;
    let mut wants_value = true;
    let mut after_comma = false;
    while let Some(token) = lexer.next()? {
        let fail = |message: &str| Err(Problem::at(text, token.at, message));
        if root.is_some() {
            return fail("dư phần này");
        }
        let node = match token.kind {
            Kind::LineComment | Kind::BlockComment => return fail("JSON không có ghi chú"),
            Kind::Open if !wants_value => return fail("thiếu dấu phẩy"),
            Kind::Open => {
                let is_key = matches!(stack.last(), Some((_, Open::Object(_, None))));
                if is_key {
                    return fail("thiếu tên của trường");
                }
                if stack.len() == DEEPEST {
                    return fail("lồng nhau quá sâu");
                }
                let open = match token.text {
                    "{" => Open::Object(vec![], None),
                    _ => Open::List(vec![]),
                };
                stack.push((token.at, open));
                after_comma = false;
                continue;
            }
            Kind::Comma => {
                if wants_value || stack.is_empty() {
                    return fail("thiếu giá trị");
                }
                wants_value = true;
                after_comma = true;
                continue;
            }
            Kind::Colon => return fail("dư dấu hai chấm"),
            Kind::Close => {
                let Some((start, open)) = stack.pop() else {
                    return fail("dư dấu ngoặc đóng");
                };
                if after_comma {
                    return fail("dư dấu phẩy ở trước");
                }
                let value = match (open, token.text) {
                    (Open::List(items), "]") => Value::List(items),
                    (Open::Object(fields, None), "}") => Value::Object(fields),
                    _ => return fail("dấu ngoặc đóng không khớp"),
                };
                Node {
                    raw: &text[start..token.at + 1],
                    value,
                }
            }
            Kind::Scalar if !wants_value => return fail("thiếu dấu phẩy"),
            Kind::Scalar => {
                if let Some((_, Open::Object(_, key @ None))) = stack.last_mut() {
                    let Some(name) = unquote(token.text) else {
                        return fail("tên của trường phải nằm trong dấu nháy kép");
                    };
                    match lexer.next()? {
                        Some(next) if next.kind == Kind::Colon => {}
                        _ => return fail("thiếu dấu hai chấm sau tên này"),
                    }
                    *key = Some(name);
                    after_comma = false;
                    continue;
                }
                let Some(value) = scalar(token.text) else {
                    return fail("đây không phải là giá trị JSON");
                };
                Node {
                    raw: token.text,
                    value,
                }
            }
        };
        after_comma = false;
        wants_value = false;
        match stack.last_mut() {
            None => root = Some(node),
            Some((_, Open::List(items))) => items.push(node),
            Some((_, Open::Object(fields, key))) => {
                fields.push((key.take().unwrap_or_default(), node));
            }
        }
    }
    root.ok_or_else(|| Problem::at(text, text.len(), "JSON này chưa hết"))
}

fn scalar(text: &str) -> Option<Value<'_>> {
    Some(match text {
        "null" => Value::Null,
        "true" => Value::Bool(true),
        "false" => Value::Bool(false),
        _ if text.starts_with('"') => Value::Text(unquote(text)?),
        _ => serde_json::from_str::<serde_json::Number>(text)
            .map(|_| Value::Number)
            .ok()?,
    })
}

/// Chữ thật của một chuỗi JSON viết kèm dấu nháy.
pub(crate) fn unquote(text: &str) -> Option<Cow<'_, str>> {
    let inner = text.strip_prefix('"')?.strip_suffix('"')?;
    if !inner.contains('\\') && !inner.bytes().any(|byte| byte < 0x20) {
        return Some(Cow::Borrowed(inner));
    }
    // Server hay viết hỏng cặp `\ud83d\ude00` hoặc để Tab trong chuỗi; đọc được tới đâu hay tới đó.
    let parsed = serde_json::from_str::<String>(text);
    Some(Cow::Owned(parsed.unwrap_or_else(|_| inner.to_owned())))
}
