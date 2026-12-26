use serde_json::{Map, Number, Value as Json};

/// Một chỗ trong một file của đặc tả.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct At {
    /// Số thứ tự của file trong `Files`.
    pub file: u16,
    /// Vị trí tính bằng byte từ đầu file.
    pub offset: u32,
}

/// Một giá trị trong file, nhớ được chỗ nó đứng để lời báo lỗi chỉ đúng dòng.
#[derive(Clone, Debug, Default)]
pub struct Node {
    pub at: At,
    pub value: Value,
}

#[derive(Clone, Debug, Default)]
pub enum Value {
    #[default]
    Null,
    Bool(bool),
    /// Nguyên văn trong file, vì `1.10` có thể là số phiên bản và số lớn không được làm tròn.
    Number(Box<str>),
    Text(Box<str>),
    List(Vec<Node>),
    Map(Vec<(Box<str>, Node)>),
    /// `!include` của RAML, chưa thay bằng nội dung file.
    Include(Box<str>),
}

impl Node {
    pub const EMPTY: Self = Self {
        at: At { file: 0, offset: 0 },
        value: Value::Null,
    };

    pub fn new(at: At, value: Value) -> Self {
        Self { at, value }
    }

    pub fn text_at(at: At, text: &str) -> Self {
        Self::new(at, Value::Text(text.into()))
    }

    pub fn map_at(at: At, entries: Vec<(&str, Self)>) -> Self {
        let entries = entries.into_iter().map(|(key, node)| (key.into(), node));
        Self::new(at, Value::Map(entries.collect()))
    }

    /// Bản sao thiếu một khóa.
    pub fn without(mut self, key: &str) -> Self {
        if let Value::Map(entries) = &mut self.value {
            entries.retain(|(name, _)| **name != *key);
        }
        self
    }

    /// Khóa viết hai lần thì lần sau thắng, như mọi bộ đọc JSON.
    pub fn get(&self, key: &str) -> Option<&Self> {
        let mut entries = self.entries().iter();
        entries
            .rfind(|(name, _)| **name == *key)
            .map(|(_, node)| node)
    }

    pub fn has(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    pub fn entries(&self) -> &[(Box<str>, Self)] {
        match &self.value {
            Value::Map(entries) => entries,
            _ => &[],
        }
    }

    pub fn list(&self) -> &[Self] {
        match &self.value {
            Value::List(items) => items,
            _ => &[],
        }
    }

    pub fn is_map(&self) -> bool {
        matches!(self.value, Value::Map(_))
    }

    pub fn text(&self) -> Option<&str> {
        match &self.value {
            Value::Text(text) => Some(text),
            _ => None,
        }
    }

    /// Chữ, hoặc số và đúng sai mà người viết quên đặt trong dấu nháy.
    pub fn plain(&self) -> Option<&str> {
        match &self.value {
            Value::Text(text) | Value::Number(text) => Some(text),
            Value::Bool(true) => Some("true"),
            Value::Bool(false) => Some("false"),
            _ => None,
        }
    }

    /// Chữ ở khóa này, trống khi không có.
    pub fn string(&self, key: &str) -> &str {
        self.get(key).and_then(Self::plain).unwrap_or_default()
    }

    /// Các chữ trong danh sách ở khóa này. Chỉ một chữ đứng riêng cũng nhận.
    pub fn strings(&self, key: &str) -> Vec<&str> {
        let Some(node) = self.get(key) else {
            return vec![];
        };
        match node.plain() {
            Some(text) => vec![text],
            None => node.list().iter().filter_map(Self::plain).collect(),
        }
    }

    pub fn flag(&self, key: &str) -> Option<bool> {
        match self.get(key)?.plain()? {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        }
    }

    pub fn is_on(&self, key: &str) -> bool {
        self.flag(key) == Some(true)
    }

    pub fn number(&self, key: &str) -> Option<f64> {
        self.get(key)?.plain()?.parse().ok()
    }

    pub fn count(&self, key: &str) -> Option<usize> {
        let number = self.number(key).filter(|number| *number >= 0.0)?;
        Some(number as usize)
    }

    pub fn to_json(&self) -> Json {
        match &self.value {
            Value::Null => Json::Null,
            Value::Bool(on) => Json::Bool(*on),
            Value::Number(text) => json_number(text),
            Value::Text(text) | Value::Include(text) => Json::String(text.to_string()),
            Value::List(items) => items.iter().map(Self::to_json).collect(),
            Value::Map(entries) => entries
                .iter()
                .map(|(key, node)| (key.to_string(), node.to_json()))
                .collect::<Map<_, _>>()
                .into(),
        }
    }
}

pub fn json_number(text: &str) -> Json {
    let number: Result<Number, _> = serde_json::from_str(text);
    number.map_or_else(|_| Json::String(text.to_owned()), Json::Number)
}
