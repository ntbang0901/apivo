//! Read JSON with positions. A trailing comma is ignored, since hand-written files often have one.

use super::{
    Broken,
    node::{At, Node, Value},
};

/// Enough for any real spec, and still far from overflowing the stack.
const DEEPEST: usize = 200;

pub fn parse(text: &str, file: u16) -> Result<Node, Broken> {
    let mut parser = Parser {
        text,
        bytes: text.as_bytes(),
        at: 0,
        file,
    };
    let node = parser.value(0)?;
    match parser.peek() {
        None => Ok(node),
        Some(_) => Err(parser.broken("there is extra text after the end of the JSON")),
    }
}

struct Parser<'t> {
    text: &'t str,
    bytes: &'t [u8],
    at: usize,
    file: u16,
}

impl Parser<'_> {
    /// The next character, after skipping whitespace.
    fn peek(&mut self) -> Option<u8> {
        while let Some(b' ' | b'\t' | b'\n' | b'\r') = self.bytes.get(self.at) {
            self.at += 1;
        }
        self.bytes.get(self.at).copied()
    }

    fn broken(&self, reason: &str) -> Broken {
        let reason = match self.bytes.get(self.at) {
            Some(_) => reason,
            None => "the file ends too early, it may be truncated",
        };
        Broken {
            reason: reason.to_owned(),
            offset: self.at,
        }
    }

    fn value(&mut self, depth: usize) -> Result<Node, Broken> {
        let next = self.peek();
        let at = At {
            file: self.file,
            offset: self.at as u32,
        };
        if depth > DEEPEST {
            return Err(self.broken("the nesting is too deep"));
        }
        let value = match next {
            Some(b'{') => self.map(depth)?,
            Some(b'[') => self.list(depth)?,
            Some(b'"') => Value::Text(self.string()?.into()),
            Some(b'-' | b'0'..=b'9') => self.number()?,
            _ => self.word()?,
        };
        Ok(Node::new(at, value))
    }

    fn map(&mut self, depth: usize) -> Result<Value, Broken> {
        self.at += 1;
        let mut entries = vec![];
        loop {
            match self.peek() {
                Some(b'}') => {
                    self.at += 1;
                    return Ok(Value::Map(entries));
                }
                Some(b'"') => {}
                _ => {
                    return Err(self.broken("expected a name in double quotes, or }"));
                }
            }
            let key = self.string()?;
            if self.peek() != Some(b':') {
                return Err(self.broken("a colon is missing after the name"));
            }
            self.at += 1;
            entries.push((key.into(), self.value(depth + 1)?));
            self.separator(b'}', "a comma or a closing } is missing")?;
        }
    }

    fn list(&mut self, depth: usize) -> Result<Value, Broken> {
        self.at += 1;
        let mut items = vec![];
        while self.peek() != Some(b']') {
            items.push(self.value(depth + 1)?);
            self.separator(b']', "a comma or a closing ] is missing")?;
        }
        self.at += 1;
        Ok(Value::List(items))
    }

    fn separator(&mut self, end: u8, reason: &str) -> Result<(), Broken> {
        match self.peek() {
            Some(b',') => {
                self.at += 1;
                Ok(())
            }
            Some(byte) if byte == end => Ok(()),
            _ => Err(self.broken(reason)),
        }
    }

    fn string(&mut self) -> Result<String, Broken> {
        let start = self.at;
        let mut has_escape = false;
        self.at += 1;
        loop {
            match self.bytes.get(self.at) {
                Some(b'"') => break,
                Some(b'\\') => {
                    has_escape = true;
                    self.at += 2;
                }
                Some(_) => self.at += 1,
                None => {
                    self.at = start;
                    return Err(Broken {
                        reason: "this string has no closing quote".into(),
                        offset: start,
                    });
                }
            }
        }
        let inside = &self.text[start + 1..self.at];
        self.at += 1;
        if !has_escape {
            return Ok(inside.to_owned());
        }
        // Raw newlines and tabs inside a string are not standard, but the intent is clear.
        let clean: String = inside
            .chars()
            .map(|c| match c {
                '\n' => "\\n".to_owned(),
                '\r' => "\\r".to_owned(),
                '\t' => "\\t".to_owned(),
                c => c.to_string(),
            })
            .collect();
        serde_json::from_str(&format!("\"{clean}\"")).map_err(|_| Broken {
            reason: "this string has an invalid \\ escape".into(),
            offset: start,
        })
    }

    fn number(&mut self) -> Result<Value, Broken> {
        let rest = &self.text[self.at..];
        let is_part = |c: char| c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | 'e' | 'E');
        let text = &rest[..rest.find(|c| !is_part(c)).unwrap_or(rest.len())];
        if serde_json::from_str::<serde_json::Number>(text).is_err() {
            return Err(self.broken("this number is invalid"));
        }
        self.at += text.len();
        Ok(Value::Number(text.into()))
    }

    fn word(&mut self) -> Result<Value, Broken> {
        let words = [
            ("true", Value::Bool(true)),
            ("false", Value::Bool(false)),
            ("null", Value::Null),
        ];
        let rest = &self.bytes[self.at..];
        for (word, value) in words {
            if rest.starts_with(word.as_bytes()) {
                self.at += word.len();
                return Ok(value);
            }
        }
        Err(self.broken("this is not a JSON value"))
    }
}
