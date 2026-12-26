use std::sync::Arc;

use quick_xml::{
    Reader, XmlVersion,
    errors::{Error, IllFormedError, SyntaxError},
    events::{BytesStart, Event},
};

use super::element::{Attribute, Element, Node, Scope, XML_NAMESPACE};
use crate::{Unreadable, decode};

/// File thật lồng nhau vài chục cấp. Sâu hơn thế thì có lẽ là file phá, và cây sâu quá làm tràn ngăn xếp.
const DEEPEST: usize = 200;
const MOST_ELEMENTS: usize = 2_000_000;

pub struct Document {
    text: String,
    pub root: Element,
}

impl Document {
    /// Dòng và cột tính từ 1 của một chỗ trong file, để báo lỗi.
    pub fn place(&self, at: usize) -> (usize, usize) {
        line_and_column(&self.text, at)
    }
}

fn line_and_column(text: &str, at: usize) -> (usize, usize) {
    let before = &text[..text.floor_char_boundary(at.min(text.len()))];
    let line = before.matches('\n').count() + 1;
    let start = before.rfind('\n').map_or(0, |found| found + 1);
    (line, before[start..].chars().count() + 1)
}

/// Không gian tên và tên của phần tử gốc, đủ để biết file thuộc định dạng nào mà không đọc hết nó.
pub fn root(bytes: &[u8]) -> Option<(String, String)> {
    let text = readable(bytes);
    let mut reader = Reader::from_str(&text);
    loop {
        match reader.read_event().ok()? {
            Event::Start(start) | Event::Empty(start) => {
                let element = element(&start, &Arc::new(Scope::default()), 0).ok()?;
                return Some((element.namespace.to_string(), element.name));
            }
            Event::Eof => return None,
            Event::Text(text) if !text.trim_ascii().is_empty() => return None,
            _ => {}
        }
    }
}

/// Chữ của file theo bảng mã nó khai, mặc định là UTF-8 hoặc UTF-16 theo BOM.
fn readable(bytes: &[u8]) -> std::borrow::Cow<'_, str> {
    let declared = bytes.strip_prefix(b"<?xml").and_then(|rest| {
        let end = rest.iter().position(|byte| *byte == b'>')?;
        let head = String::from_utf8_lossy(&rest[..end]).into_owned();
        let (_, after) = head.split_once("encoding")?;
        let after = after.trim_start().strip_prefix('=')?.trim_start();
        let quote = after.chars().next()?;
        let name = after.strip_prefix(quote)?.split(quote).next()?;
        encoding_rs::Encoding::for_label(name.as_bytes())
    });
    match declared {
        Some(encoding) if encoding != encoding_rs::UTF_8 => encoding.decode(bytes).0,
        _ => decode(bytes),
    }
}

pub fn parse(bytes: &[u8]) -> Result<Document, Unreadable> {
    let text = readable(bytes).into_owned();
    match build(&text) {
        Ok(root) => Ok(Document { root, text }),
        Err((message, at)) => Err(Unreadable {
            message,
            at: Some(line_and_column(&text, at)),
        }),
    }
}

fn build(text: &str) -> Result<Element, (String, usize)> {
    let mut reader = Reader::from_str(text);
    let mut open: Vec<Element> = vec![];
    let mut count = 0;
    let top = Arc::new(Scope {
        own: vec![("xml".into(), XML_NAMESPACE.into())],
        outer: None,
    });
    loop {
        let from = reader.buffer_position() as usize;
        let event = reader.read_event().map_err(|error| {
            let at = reader.error_position() as usize;
            (explain(&error), at)
        })?;
        match event {
            Event::Start(ref start) | Event::Empty(ref start) => {
                count += 1;
                if open.len() >= DEEPEST {
                    return Err((format!("XML lồng nhau sâu hơn {DEEPEST} cấp"), from));
                }
                if count > MOST_ELEMENTS {
                    return Err(("file này có quá nhiều phần tử".into(), from));
                }
                let scope = open.last().map_or(&top, |parent| &parent.scope);
                let mut element = element(start, scope, from).map_err(|error| (error, from))?;
                element.tag_end = reader.buffer_position() as usize;
                if matches!(event, Event::Start(_)) {
                    element.inside = Some((element.tag_end, element.tag_end));
                    open.push(element);
                } else {
                    match open.last_mut() {
                        Some(parent) => parent.children.push(Node::Element(element)),
                        None => return Ok(element),
                    }
                }
            }
            Event::End(_) => {
                let Some(mut done) = open.pop() else {
                    return Err(("thẻ đóng không có thẻ mở".into(), from));
                };
                if let Some((_, end)) = &mut done.inside {
                    *end = from;
                }
                match open.last_mut() {
                    Some(parent) => parent.children.push(Node::Element(done)),
                    None => return Ok(done),
                }
            }
            Event::Text(content) => push_text(&mut open, &content.xml10_content()),
            Event::CData(content) => push_text(&mut open, &content.xml10_content()),
            Event::GeneralRef(reference) => {
                let found = match reference.resolve_char_ref() {
                    Ok(Some(found)) => Some(found.to_string()),
                    Ok(None) => {
                        quick_xml::escape::resolve_predefined_entity(&reference).map(str::to_owned)
                    }
                    Err(_) => None,
                };
                let found = found.ok_or_else(|| (custom_entity(&reference), from))?;
                push_text(&mut open, &found);
            }
            Event::DocType(declaration) if declaration.contains("<!ENTITY") => {
                let message = "file tự định nghĩa thực thể XML; app không đọc loại file này vì nó \
                               có thể sai app đọc file khác trên máy";
                return Err((message.into(), from));
            }
            Event::Eof => {
                return Err(match open.last() {
                    Some(element) => (
                        format!(
                            "thẻ <{}> chưa được đóng, file có thể bị cắt cụt",
                            element.tag
                        ),
                        element.at,
                    ),
                    None => ("file không có phần tử XML nào".into(), 0),
                });
            }
            _ => {}
        }
    }
}

fn push_text(open: &mut [Element], text: &str) {
    let Some(parent) = open.last_mut() else {
        return;
    };
    match parent.children.last_mut() {
        Some(Node::Text(known)) => known.push_str(text),
        _ => parent.children.push(Node::Text(text.to_owned())),
    }
}

fn element(start: &BytesStart, outer: &Arc<Scope>, at: usize) -> Result<Element, String> {
    let tag = start.name().0.to_owned();
    let mut attributes = vec![];
    let mut own = vec![];
    for attribute in start.attributes() {
        let attribute = attribute.map_err(|_| "thuộc tính của thẻ này viết sai".to_owned())?;
        let value = attribute
            .normalized_value(XmlVersion::Implicit1_0)
            .map_err(|_| {
                "thuộc tính của thẻ này dùng thực thể tự định nghĩa hoặc viết sai".to_owned()
            })?;
        let key = attribute.key.0;
        if key == "xmlns" {
            own.push((String::new(), Arc::from(&*value)));
        } else if let Some(prefix) = key.strip_prefix("xmlns:") {
            own.push((prefix.to_owned(), Arc::from(&*value)));
        }
        attributes.push(Attribute {
            tag: key.to_owned(),
            value: value.into_owned(),
        });
    }
    let scope = if own.is_empty() {
        outer.clone()
    } else {
        Arc::new(Scope {
            own,
            outer: Some(outer.clone()),
        })
    };
    let (prefix, name) = tag.split_once(':').unwrap_or(("", &tag));
    let namespace = scope.find(prefix).cloned().unwrap_or_default();
    Ok(Element {
        name: name.to_owned(),
        namespace,
        tag,
        attributes,
        children: vec![],
        at,
        tag_end: at,
        inside: None,
        scope,
    })
}

fn custom_entity(name: &str) -> String {
    format!("file dùng thực thể &{name}; tự định nghĩa; app không đọc thực thể tự định nghĩa")
}

fn explain(error: &Error) -> String {
    match error {
        Error::IllFormed(IllFormedError::MismatchedEndTag { expected, found }) => {
            format!("cần đóng thẻ {expected} trước, nhưng gặp </{found}>")
        }
        Error::IllFormed(IllFormedError::UnmatchedEndTag(name)) => {
            format!("</{name}> không có thẻ mở")
        }
        Error::Syntax(SyntaxError::UnclosedCData) => "CDATA này chưa được đóng".into(),
        Error::Syntax(SyntaxError::UnclosedComment) => "ghi chú này chưa được đóng".into(),
        Error::Syntax(_) => "thẻ này chưa được đóng".into(),
        _ => "XML viết sai ở đây".into(),
    }
}
