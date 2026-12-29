use serde_json::{Map, Number, Value as Json};

/// A place in one file of the spec.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct At {
    /// Index of the file in `Files`.
    pub file: u16,
    /// Position in bytes from the start of the file.
    pub offset: u32,
}

/// A value in the file that remembers where it stands, so errors point at the right line.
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
    /// As written in the file, since `1.10` may be a version and big numbers must not be rounded.
    Number(Box<str>),
    Text(Box<str>),
    List(Vec<Node>),
    Map(Vec<(Box<str>, Node)>),
    /// RAML `!include`, not yet replaced by the file content.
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

    /// How many nodes there are, and how many lists and maps are open at the deepest one.
    pub fn extent(&self) -> (usize, usize) {
        let within = |(size, depth): (usize, usize), one: &Self| {
            let (more, inside) = one.extent();
            (size + more, depth.max(inside + 1))
        };
        match &self.value {
            Value::List(items) => items.iter().fold((1, 1), within),
            Value::Map(entries) => entries.iter().map(|(_, one)| one).fold((1, 1), within),
            _ => (1, 0),
        }
    }

    /// A copy without one key.
    pub fn without(mut self, key: &str) -> Self {
        if let Value::Map(entries) = &mut self.value {
            entries.retain(|(name, _)| **name != *key);
        }
        self
    }

    /// A key written twice: the last wins, like every JSON reader.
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

    /// A string, or a number or boolean whose author forgot the quotes.
    pub fn plain(&self) -> Option<&str> {
        match &self.value {
            Value::Text(text) | Value::Number(text) => Some(text),
            Value::Bool(true) => Some("true"),
            Value::Bool(false) => Some("false"),
            _ => None,
        }
    }

    /// The text at this key, empty when absent.
    pub fn string(&self, key: &str) -> &str {
        self.get(key).and_then(Self::plain).unwrap_or_default()
    }

    /// The strings of the list at this key. A single bare string is accepted too.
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
