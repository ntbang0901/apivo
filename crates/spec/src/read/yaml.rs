//! Đọc YAML 1.2 kèm vị trí.

use std::{borrow::Cow, collections::HashMap};

use serde_saphyr::granit_parser::{self, ErrorKind, Event, Parser, ScalarStyle, ScanError, Tag};

use super::{
    Broken,
    node::{At, Node, Value},
};

/// Một file nhỏ dùng `*tên` chồng lên nhau có thể nở ra hàng tỉ phần tử.
const MOST_COPIED: usize = 500_000;
const DEEPEST: usize = 200;

pub fn parse(text: &str, file: u16) -> Result<Node, Broken> {
    read(text, file).or_else(|broken| match without_controls(text) {
        Some(clean) => read(&clean, file),
        None => Err(broken),
    })
}

/// YAML cấm ký tự điều khiển, nhưng file thật vẫn có. Chữ thay vào dài đúng bằng chữ cũ để vị trí không
/// lệch.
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
        // Tên trong đặc tả, ví dụ một đường dẫn kèm query, có khi dài hơn mức mặc định.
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
    /// Các phần có `&tên`, theo số mà bộ tách từ đặt cho chúng.
    known: HashMap<usize, Node>,
    room: usize,
    done: Option<Node>,
}

struct Open {
    node: Node,
    anchor: usize,
    key: Option<Box<str>>,
    /// Các khóa lấy từ `<<`, khóa viết thẳng cùng tên sẽ thay chúng.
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
                let node = self.known.get(&anchor_id).cloned().unwrap_or_default();
                self.room = self
                    .room
                    .checked_sub(size(&node))
                    .ok_or("các chỗ dùng lại bằng dấu * nở ra quá lớn")?;
                self.close(node, 0)
            }
            _ => Ok(()),
        }
    }

    fn start(&mut self, node: Node, anchor: usize) -> Result<(), &'static str> {
        if self.open.len() > DEEPEST {
            return Err("các phần lồng vào nhau quá sâu");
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

/// `<<: *chung` thêm những khóa chưa có.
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

fn size(node: &Node) -> usize {
    let inside: usize = match &node.value {
        Value::List(items) => items.iter().map(size).sum(),
        Value::Map(entries) => entries.iter().map(|(_, node)| size(node)).sum(),
        _ => 0,
    };
    inside + 1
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
            // `007` và `0x1F` hầu như luôn là mã chứ không phải số để tính.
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
        Kind::UnclosedQuotedScalar => "chuỗi này không có dấu nháy đóng",
        Kind::UnclosedFlowCollection { .. }
        | Kind::UnexpectedEofFlowMapping
        | Kind::UnexpectedEofFlowSequence
        | Kind::UnexpectedEofImplicitFlowMapping => "thiếu dấu đóng ngoặc } hoặc ]",
        Kind::ExpectedFlowMappingSeparator | Kind::ExpectedFlowSequenceSeparator => {
            "thiếu dấu phẩy, hoặc thiếu dấu đóng ngoặc"
        }
        Kind::TabNotAllowed
        | Kind::TabInBlockIndentation
        | Kind::TabInIndentation
        | Kind::TabAtBlockScalarStart => "thụt lề bằng dấu tab, YAML chỉ nhận dấu cách",
        Kind::UnknownAnchor => "dấu * ở đây nhắc tới một tên chưa được đặt bằng dấu &",
        Kind::MappingValueNotAllowed | Kind::InvalidColonPlacement => {
            "dấu hai chấm không đúng chỗ. Chữ có dấu hai chấm thì phải đặt trong dấu nháy"
        }
        Kind::SimpleKeyExpected | Kind::InvalidSimpleKey => "thiếu dấu hai chấm sau tên",
        Kind::ExpectedBlockMappingKey
        | Kind::ExpectedBlockSequenceEntry
        | Kind::InvalidIndentation
        | Kind::InvalidBlockScalarIndent
        | Kind::InvalidQuotedScalarIndent
        | Kind::InvalidFlowScalarIndent
        | Kind::MappingKeyNotAllowed
        | Kind::BlockSequenceEntryNotAllowed => "dòng này thụt lề không khớp với các dòng ở trên",
        Kind::UnexpectedCharacter { .. } => {
            "chữ bắt đầu bằng ký tự đặc biệt thì phải đặt trong dấu nháy"
        }
        _ => "chỗ này không đúng cú pháp YAML",
    };
    Broken {
        reason: reason.to_owned(),
        offset: error.marker().byte_offset().unwrap_or(text.len()),
    }
}
