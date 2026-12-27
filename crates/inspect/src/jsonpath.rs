//! Lọc JSON bằng JSONPath (RFC 9535).

use std::{borrow::Cow, time::Duration};

use jsonpath_rust::{
    parser::{errors::JsonPathError, model::Segment, model::Selector, parse_json_path},
    query::{js_path_process, queryable::Queryable},
};

use crate::{
    BadExpression, Filtered, Origins, guard,
    json::{self, Node, Value},
};

/// Biểu thức chỉ trỏ tới một chỗ thì kết quả là chính giá trị đó, còn lại là một danh sách. Thiếu `$`
/// ở đầu cũng được.
pub fn filter(text: &str, expression: &str, limit: Duration) -> Result<Filtered, BadExpression> {
    let added = missing_root(expression);
    let rooted = format!("{added}{expression}");
    let query = parse_json_path(&rooted).map_err(|error| {
        let mut bad = explain(&rooted, error);
        bad.at = bad.at.map(|at| at.saturating_sub(added.len()));
        bad
    })?;
    guard::within(limit, || {
        if json::is_deeper_than(text, json::DEEPEST) {
            return Err(BadExpression::too_deep());
        }
        let root = json::parse(text).map_err(|_| {
            BadExpression::new(
                "JSONPath cần đúng một giá trị JSON, còn nội dung này viết sai hoặc gồm nhiều giá trị \
                 nối nhau; nhiều giá trị thì hãy lọc bằng jq",
            )
        })?;
        let found = js_path_process(&query, &root)
            .map_err(|_| BadExpression::new("biểu thức này không chọn ra giá trị nào"))?;
        // Các đoạn kết quả đều là lát cắt của bản gốc nên địa chỉ của chúng cho biết vị trí.
        let start = |node: &Node<'_>| node.raw.as_ptr() as usize - text.as_ptr() as usize;
        let is_single = query.segments.iter().all(is_exact);
        if let ([only], true) = (found.as_slice(), is_single) {
            return Ok(Filtered {
                text: only.val.raw.to_owned(),
                count: 1,
                origins: Some(Origins::One(start(only.val))),
            });
        }
        let mut list = String::from("[");
        for (index, result) in found.iter().enumerate() {
            guard::tick();
            if index > 0 {
                list.push_str(",\n");
            }
            list.push_str(result.val.raw);
        }
        list.push(']');
        Ok(Filtered {
            text: list,
            count: found.len(),
            origins: Some(Origins::List(
                found.iter().map(|result| start(result.val)).collect(),
            )),
        })
    })?
}

fn missing_root(expression: &str) -> &'static str {
    match expression.chars().next() {
        Some('.' | '[') => "$",
        Some(first) if first.is_alphabetic() || first == '_' => "$.",
        _ => "",
    }
}

fn is_exact(segment: &Segment) -> bool {
    matches!(
        segment,
        Segment::Selector(Selector::Name(_) | Selector::Index(_))
    )
}

fn explain(expression: &str, error: JsonPathError) -> BadExpression {
    match error {
        JsonPathError::PestError(error) => {
            let column = column_in(&error.to_string());
            let length = expression.chars().count();
            BadExpression {
                message: if column > length {
                    "biểu thức này còn thiếu phần sau".into()
                } else {
                    "không hiểu biểu thức từ chỗ này".into()
                },
                at: Some((column - 1).min(length)),
            }
        }
        JsonPathError::MaxNestingDepthExceeded(_) => {
            BadExpression::new("biểu thức này lồng nhau quá sâu")
        }
        _ => BadExpression::new("không hiểu biểu thức này"),
    }
}

/// Thư viện không cho đọc thẳng vị trí, nhưng lời báo của nó luôn mở đầu bằng `--> dòng:cột`.
fn column_in(message: &str) -> usize {
    let place = message
        .trim_start()
        .strip_prefix("--> ")
        .unwrap_or_default();
    let place = place.lines().next().unwrap_or_default();
    let column = place.split(':').nth(1).and_then(|text| text.parse().ok());
    column.unwrap_or(1)
}

/// Số nguyên lớn hơn mức này không còn đúng khi đổi sang số thực.
const EXACT: u64 = 1 << 53;

impl Node<'_> {
    fn made(value: Value<'static>) -> Self {
        Self { raw: "", value }
    }

    fn integer(&self) -> Option<i64> {
        match self.value {
            Value::Number => self.raw.parse().ok(),
            Value::Made(number) => (number.fract() == 0.0).then_some(number as i64),
            _ => None,
        }
    }

    fn number(&self) -> Option<f64> {
        match self.value {
            Value::Number => self.raw.parse().ok(),
            Value::Made(number) => Some(number),
            _ => None,
        }
    }
}

impl PartialEq for Node<'_> {
    fn eq(&self, other: &Self) -> bool {
        match (&self.value, &other.value) {
            (Value::Null, Value::Null) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Number | Value::Made(_), Value::Number | Value::Made(_)) => {
                match (self.integer(), other.integer()) {
                    (Some(a), Some(b)) => a == b,
                    _ => self.number() == other.number(),
                }
            }
            (Value::Text(a), Value::Text(b)) => a == b,
            (Value::List(a), Value::List(b)) => a == b,
            (Value::Object(a), Value::Object(b)) => {
                a.len() == b.len()
                    && a.iter().all(|(key, value)| {
                        b.iter().any(|(name, other)| key == name && value == other)
                    })
            }
            _ => false,
        }
    }
}

impl From<&str> for Node<'_> {
    fn from(text: &str) -> Self {
        text.to_owned().into()
    }
}

impl From<String> for Node<'_> {
    fn from(text: String) -> Self {
        Self::made(Value::Text(Cow::Owned(text)))
    }
}

impl From<bool> for Node<'_> {
    fn from(value: bool) -> Self {
        Self::made(Value::Bool(value))
    }
}

impl From<i64> for Node<'_> {
    fn from(value: i64) -> Self {
        (value as f64).into()
    }
}

impl From<f64> for Node<'_> {
    fn from(value: f64) -> Self {
        Self::made(Value::Made(value))
    }
}

impl<'a> From<Vec<Node<'a>>> for Node<'a> {
    fn from(items: Vec<Node<'a>>) -> Self {
        Self {
            raw: "",
            value: Value::List(items),
        }
    }
}

/// Mọi bước duyệt của thư viện đều đi qua đây, nên đây cũng là chỗ canh giờ.
impl Queryable for Node<'_> {
    fn get(&self, key: &str) -> Option<&Self> {
        guard::tick();
        match &self.value {
            // Khóa trùng tên thì cái viết sau thắng, như khi đọc bằng JavaScript.
            Value::Object(fields) => {
                let mut fields = fields.iter().rev();
                fields.find(|(name, _)| name == key).map(|(_, value)| value)
            }
            _ => None,
        }
    }

    fn as_array(&self) -> Option<&Vec<Self>> {
        guard::tick();
        match &self.value {
            Value::List(items) => Some(items),
            _ => None,
        }
    }

    fn as_object(&self) -> Option<Vec<(&str, &Self)>> {
        guard::tick();
        match &self.value {
            Value::Object(fields) => {
                Some(fields.iter().map(|(key, value)| (&**key, value)).collect())
            }
            _ => None,
        }
    }

    fn as_str(&self) -> Option<&str> {
        match &self.value {
            Value::Text(text) => Some(text),
            _ => None,
        }
    }

    // Thư viện đổi mọi số sang số thực trước khi so. Số nguyên quá lớn được giấu đi ở đây để nó so
    // bằng `==` ở trên, đúng tới từng chữ số.
    fn as_i64(&self) -> Option<i64> {
        self.integer().filter(|value| value.unsigned_abs() < EXACT)
    }

    fn as_f64(&self) -> Option<f64> {
        self.number().filter(|value| {
            value.abs() < EXACT as f64 || (value.fract() == 0.0 && self.integer().is_none())
        })
    }

    fn as_bool(&self) -> Option<bool> {
        match self.value {
            Value::Bool(value) => Some(value),
            _ => None,
        }
    }

    fn null() -> Self {
        Self::default()
    }
}
