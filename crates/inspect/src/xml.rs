//! Làm đẹp XML mà không đổi nội dung: chỉ thêm bớt khoảng trắng giữa các thẻ nằm cạnh nhau. Phần tử
//! có chữ bên trong được giữ nguyên từng ký tự, vì khoảng trắng ở đó có nghĩa.

use quick_xml::{Reader, errors::Error, events::Event};

use crate::{DEEPEST_INDENT, Problem};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Open,
    Close,
    /// Thẻ tự đóng, ghi chú, khai báo.
    Whole,
    Blank,
}

struct Piece {
    kind: Kind,
    from: usize,
    to: usize,
    /// Với thẻ mở: giữ nguyên cả phần tử, và phần tử đó kết thúc ở mẩu nào.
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
    // Các thẻ đang mở, và phần tử đó đã có thẻ con nào chưa.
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
                    return Err(Problem::at(text, from, "chữ nằm ngoài mọi thẻ"));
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
                    // Không có thẻ con thì khoảng trắng bên trong là nội dung.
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
            let message = "thẻ này chưa được đóng";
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
