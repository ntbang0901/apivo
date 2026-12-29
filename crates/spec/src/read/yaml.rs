//! Read YAML 1.2 with positions.

use std::{borrow::Cow, collections::HashMap};

use serde_saphyr::granit_parser::{self, ErrorKind, Event, Parser, ScalarStyle, ScanError, Tag};

use super::{
    Broken,
    node::{At, Node, Value},
};

/// A small file stacking `*name` aliases can expand into billions of elements.
const MOST_COPIED: usize = 500_000;
const DEEPEST: usize = 200;
const TOO_DEEP: &str = "the nesting is too deep";

pub fn parse(text: &str, file: u16) -> Result<Node, Broken> {
    read(text, file).or_else(|broken| match without_controls(text) {
        Some(clean) => read(&clean, file),
        None => Err(broken),
    })
}

/// YAML forbids control characters, but real files have them. The replacement is exactly as long, so positions do not
/// shift.
fn without_controls(text: &str) -> Option<String> {
    let is_bad = |c: char| c.is_control() && !matches!(c, '\n' | '\r' | '\t' | '\u{85}');
    text.contains(is_bad).then(|| {
        let clean = |c: char| match c {
            c if !is_bad(c) => c,
            c if c.len_utf8() == 1 => ' ',
            _ => '\u{a0}',
        };
        text.chars().map(clean).collect()
    })
}

fn read(text: &str, file: u16) -> Result<Node, Broken> {
    let options = granit_parser::options! {
        emit_comments: false,
        // Names in a spec, such as a path with a query, can exceed the default limit.
        simple_key_max_lookahead: 16 * 1024,
    };
    let mut builder = Builder {
        file,
        open: vec![],
        known: HashMap::new(),
        room: MOST_COPIED,
        done: None,
    };
    for next in Parser::new_from_str_with_options(text, options) {
        let (event, span) = next.map_err(|error| broken(&error, text))?;
        let offset = span.start.byte_offset().unwrap_or_default();
        if matches!(event, Event::DocumentEnd { .. }) {
            break;
        }
        builder.take(event, offset).map_err(|reason| Broken {
            reason: reason.to_owned(),
            offset,
        })?;
    }
    Ok(builder.done.unwrap_or_default())
}

struct Builder {
    file: u16,
    open: Vec<Open>,
    /// Parts with `&name`, by the number the tokenizer gave them.
    known: HashMap<usize, Node>,
    room: usize,
    done: Option<Node>,
}

struct Open {
    node: Node,
    anchor: usize,
    key: Option<Box<str>>,
    /// Keys taken from `<<`; keys written directly with the same name replace them.
    merged: Vec<Box<str>>,
}

impl Builder {
    fn take(&mut self, event: Event<'_>, offset: usize) -> Result<(), &'static str> {
        let at = At {
            file: self.file,
            offset: offset as u32,
        };
        match event {
            Event::Scalar {
                value,
                style,
                anchor_id,
                tag,
                ..
            } => self.close(Node::new(at, scalar(value, style, tag)), anchor_id),
            Event::SequenceStart { anchor_id, .. } => {
                self.start(Node::new(at, Value::List(vec![])), anchor_id)
            }
            Event::MappingStart { anchor_id, .. } => {
                self.start(Node::new(at, Value::Map(vec![])), anchor_id)
            }
            Event::SequenceEnd { .. } | Event::MappingEnd { .. } => match self.open.pop() {
                Some(open) => self.close(open.node, open.anchor),
                None => Ok(()),
            },
            Event::Alias { anchor_id, .. } => {
                let Some(node) = self.known.get(&anchor_id) else {
                    return self.close(Node::default(), 0);
                };
                let (size, depth) = node.extent();
                self.room = self
                    .room
                    .checked_sub(size)
                    .ok_or("the * aliases expand into something too large")?;
                // Aliases inside aliases add up, so the depth is not limited by `open` alone.
                if self.open.len() + depth > DEEPEST {
                    return Err(TOO_DEEP);
                }
                let node = node.clone();
                self.close(node, 0)
            }
            _ => Ok(()),
        }
    }

    fn start(&mut self, node: Node, anchor: usize) -> Result<(), &'static str> {
        if self.open.len() > DEEPEST {
            return Err(TOO_DEEP);
        }
        self.open.push(Open {
            node,
            anchor,
            key: None,
            merged: vec![],
        });
        Ok(())
    }

    fn close(&mut self, node: Node, anchor: usize) -> Result<(), &'static str> {
        if anchor != 0 {
            self.known.insert(anchor, node.clone());
        }
        let Some(parent) = self.open.last_mut() else {
            self.done.get_or_insert(node);
            return Ok(());
        };
        match &mut parent.node.value {
            Value::List(items) => items.push(node),
            Value::Map(entries) => match parent.key.take() {
                None => parent.key = Some(node.plain().unwrap_or("null").into()),
                Some(key) if *key == *"<<" => {
                    let before = entries.len();
                    merge(entries, node);
                    let added = entries[before..].iter().map(|(key, _)| key.clone());
                    parent.merged.extend(added);
                }
                Some(key) => {
                    if parent.merged.contains(&key) {
                        parent.merged.retain(|known| *known != key);
                        entries.retain(|(known, _)| *known != key);
                    }
                    entries.push((key, node));
                }
            },
            _ => {}
        }
        Ok(())
    }
}

/// `<<: *shared` adds the keys not present yet.
fn merge(entries: &mut Vec<(Box<str>, Node)>, node: Node) {
    match node.value {
        Value::Map(more) => {
            for (key, value) in more {
                if entries.iter().all(|(known, _)| *known != key) {
                    entries.push((key, value));
                }
            }
        }
        Value::List(items) => items.into_iter().for_each(|item| merge(entries, item)),
        _ => {}
    }
}

fn scalar(text: Cow<'_, str>, style: ScalarStyle, tag: Option<Cow<'_, Tag>>) -> Value {
    if let Some(tag) = &tag {
        if tag.suffix().ends_with("include") && !tag.is_yaml_core_schema() {
            return Value::Include(text.into());
        }
        if tag.core_suffix() == Some("str") {
            return Value::Text(text.into());
        }
    }
    if !matches!(style, ScalarStyle::Plain { .. }) {
        return Value::Text(text.into());
    }
    match &*text {
        "" | "~" | "null" | "Null" | "NULL" => Value::Null,
        "true" | "True" | "TRUE" => Value::Bool(true),
        "false" | "False" | "FALSE" => Value::Bool(false),
        _ => {
            let number = text.strip_prefix('+').unwrap_or(&text);
            // `007` and `0x1F` are nearly always codes rather than numbers to compute with.
            let is_number = number.starts_with(|c: char| c.is_ascii_digit() || c == '-')
                && serde_json::from_str::<serde_json::Number>(number).is_ok();
            if is_number {
                Value::Number(number.into())
            } else {
                Value::Text(text.into())
            }
        }
    }
}

fn broken(error: &ScanError, text: &str) -> Broken {
    use ErrorKind as Kind;
    let reason = match error.kind() {
        Kind::UnclosedQuotedScalar => "this string has no closing quote",
        Kind::UnclosedFlowCollection { .. }
        | Kind::UnexpectedEofFlowMapping
        | Kind::UnexpectedEofFlowSequence
        | Kind::UnexpectedEofImplicitFlowMapping => "a closing } or ] is missing",
        Kind::ExpectedFlowMappingSeparator | Kind::ExpectedFlowSequenceSeparator => {
            "a comma or a closing bracket is missing"
        }
        Kind::TabNotAllowed
        | Kind::TabInBlockIndentation
        | Kind::TabInIndentation
        | Kind::TabAtBlockScalarStart => "indented with a tab, YAML only accepts spaces",
        Kind::UnknownAnchor => "the * here refers to a name not yet defined with &",
        Kind::MappingValueNotAllowed | Kind::InvalidColonPlacement => {
            "a colon in the wrong place. Text containing a colon must be quoted"
        }
        Kind::SimpleKeyExpected | Kind::InvalidSimpleKey => "a colon is missing after the name",
        Kind::ExpectedBlockMappingKey
        | Kind::ExpectedBlockSequenceEntry
        | Kind::InvalidIndentation
        | Kind::InvalidBlockScalarIndent
        | Kind::InvalidQuotedScalarIndent
        | Kind::InvalidFlowScalarIndent
        | Kind::MappingKeyNotAllowed
        | Kind::BlockSequenceEntryNotAllowed => {
            "this line's indentation does not match the lines above"
        }
        Kind::UnexpectedCharacter { .. } => "text starting with a special character must be quoted",
        _ => "this is not valid YAML",
    };
    Broken {
        reason: reason.to_owned(),
        offset: error.marker().byte_offset().unwrap_or(text.len()),
    }
}
