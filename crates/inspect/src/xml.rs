//! Formats XML without changing the content: only adds or removes whitespace between adjacent tags. An element
//! with text inside is kept character for character, because whitespace matters there.

use quick_xml::{Reader, errors::Error, events::Event};

use crate::{DEEPEST_INDENT, Problem};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Open,
    Close,
    /// Self-closing tags, comments, declarations.
    Whole,
    Blank,
}

struct Piece {
    kind: Kind,
    from: usize,
    to: usize,
    /// For an opening tag: keep the whole element as is, and the token where it ends.
    keep: bool,
    close: usize,
}

pub fn pretty(text: &str, indent: &str) -> Result<String, Problem> {
    let pieces = read(text)?;
    let mut out = String::with_capacity(text.len() + text.len() / 4);
    let mut depth = 0;
    let mut at = 0;
    while let Some(piece) = pieces.get(at) {
        let Piece {
            kind,
            from,
            to,
            keep,
            close,
        } = *piece;
        at += 1;
        if kind == Kind::Blank {
            continue;
        }
        if kind == Kind::Close {
            depth -= 1;
        }
        let end = if kind == Kind::Open && keep {
            at = close + 1;
            pieces[close].to
        } else {
            to
        };
        if !out.is_empty() {
            out.push('\n');
            for _ in 0..depth.min(DEEPEST_INDENT) {
                out.push_str(indent);
            }
        }
        out.push_str(&text[from..end]);
        if kind == Kind::Open && !keep {
            depth += 1;
        }
    }
    Ok(out)
}

fn read(text: &str) -> Result<Vec<Piece>, Problem> {
    let mut reader = Reader::from_str(text);
    let mut pieces: Vec<Piece> = vec![];
    // The open tags, and whether that element already has a child tag.
    let mut open: Vec<(usize, bool)> = vec![];
    loop {
        let from = reader.buffer_position() as usize;
        let event = reader
            .read_event()
            .map_err(|error| Problem::at(text, place(text, &reader), explain(&error)))?;
        let to = reader.buffer_position() as usize;
        let kind = match event {
            Event::Eof => break,
            Event::Start(_) => Kind::Open,
            Event::End(_) => Kind::Close,
            Event::Text(_) if text[from..to].trim_ascii().is_empty() => Kind::Blank,
            Event::Text(_) | Event::CData(_) | Event::GeneralRef(_) => {
                let Some((parent, _)) = open.last() else {
                    return Err(Problem::at(text, from, "text outside of any element"));
                };
                pieces[*parent].keep = true;
                Kind::Blank
            }
            _ => Kind::Whole,
        };
        let index = pieces.len();
        match kind {
            Kind::Open => {
                mark_parent(&mut open);
                open.push((index, false));
            }
            Kind::Whole => mark_parent(&mut open),
            Kind::Close => {
                if let Some((start, has_children)) = open.pop() {
                    pieces[start].close = index;
                    // Without a child tag, the whitespace inside is content.
                    pieces[start].keep |= !has_children;
                }
            }
            Kind::Blank => {}
        }
        let keep = kind == Kind::Open && text[from..to].contains("xml:space");
        pieces.push(Piece {
            kind,
            from,
            to,
            keep,
            close: index,
        });
    }
    match open.last() {
        Some((start, _)) => {
            let message = "this tag is never closed";
            Err(Problem::at(text, pieces[*start].from, message))
        }
        None => Ok(pieces),
    }
}

fn mark_parent(open: &mut [(usize, bool)]) {
    if let Some((_, has_children)) = open.last_mut() {
        *has_children = true;
    }
}

fn place(text: &str, reader: &Reader<&[u8]>) -> usize {
    let at = (reader.error_position() as usize).min(text.len());
    text.floor_char_boundary(at)
}

fn explain(error: &Error) -> String {
    use quick_xml::errors::{IllFormedError, SyntaxError};
    match error {
        Error::IllFormed(IllFormedError::MismatchedEndTag { expected, found }) => {
            format!("</{expected}> is expected first, but found </{found}>")
        }
        Error::IllFormed(IllFormedError::UnmatchedEndTag(name)) => {
            format!("</{name}> has no opening tag")
        }
        Error::Syntax(SyntaxError::UnclosedCData) => "this CDATA section is never closed".into(),
        Error::Syntax(SyntaxError::UnclosedComment) => "this comment is never closed".into(),
        Error::Syntax(_) => "this tag is never closed".into(),
        _ => "the XML is invalid here".into(),
    }
}
