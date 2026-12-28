use super::{
    lexer::{Kind, Lexer},
    unquote,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Segment {
    Name(String),
    Index(usize),
}

/// The value at one place in JSON.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Located {
    pub path: Vec<Segment>,
    /// The text of the value, in bytes.
    pub from: usize,
    pub to: usize,
}

struct Level {
    start: usize,
    is_list: bool,
    index: usize,
    /// The name of the field being read, still quoted.
    key: Option<(usize, usize)>,
    after_colon: bool,
}

/// The value at byte `at`. On a field name it means that field's value; on a bracket or whitespace it
/// means the whole enclosing part. `None` when the place is outside every value. Only for text already
/// known to be JSON; other text may still get an answer, but a meaningless one.
pub fn locate(text: &str, at: usize) -> Option<Located> {
    let mut lexer = Lexer::new(text);
    let mut levels: Vec<Level> = vec![];
    // On a key, wait for its value before answering.
    let mut on_key = false;
    while let Some(token) = lexer.next().ok()? {
        let end = token.at + token.text.len();
        if token.at > at && !on_key {
            return enclosing(text, lexer, &levels);
        }
        match token.kind {
            Kind::LineComment | Kind::BlockComment => {}
            Kind::Comma => {
                if let Some(level) = levels.last_mut() {
                    level.index += 1;
                    level.key = None;
                    level.after_colon = false;
                }
            }
            Kind::Colon => levels.last_mut()?.after_colon = true,
            Kind::Open => {
                levels.push(Level {
                    start: token.at,
                    is_list: token.text == "[",
                    index: 0,
                    key: None,
                    after_colon: false,
                });
                if at < end || on_key {
                    return enclosing(text, lexer, &levels);
                }
            }
            Kind::Close => {
                let closed = levels.last()?.start;
                if at < end {
                    let path = path_of(text, &levels[..levels.len() - 1]);
                    return Some(Located {
                        path,
                        from: closed,
                        to: end,
                    });
                }
                levels.pop();
            }
            Kind::Scalar => {
                let is_key = levels
                    .last()
                    .is_some_and(|level| !level.is_list && !level.after_colon);
                // A cursor right after the last character still points at it.
                let is_here = at <= end || on_key;
                if is_key {
                    levels.last_mut()?.key = Some((token.at, end));
                    on_key = is_here;
                } else if is_here {
                    return Some(Located {
                        path: path_of(text, &levels),
                        from: token.at,
                        to: end,
                    });
                }
            }
        }
    }
    None
}

/// The enclosing part, read on to its closing bracket.
fn enclosing(text: &str, mut lexer: Lexer<'_>, levels: &[Level]) -> Option<Located> {
    let (level, outer) = levels.split_last()?;
    // The last token may have opened or closed a pair, so read again from the opening to be sure.
    lexer.rewind(level.start);
    let mut depth = 0usize;
    while let Some(token) = lexer.next().ok()? {
        match token.kind {
            Kind::Open => depth += 1,
            Kind::Close => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return Some(Located {
                path: path_of(text, outer),
                from: level.start,
                to: token.at + 1,
            });
        }
    }
    None
}

fn path_of(text: &str, levels: &[Level]) -> Vec<Segment> {
    let segment = |level: &Level| match level.key {
        _ if level.is_list => Segment::Index(level.index),
        Some((from, to)) => {
            let raw = &text[from..to];
            Segment::Name(unquote(raw).map_or_else(|| raw.to_owned(), Into::into))
        }
        None => Segment::Name(String::new()),
    };
    levels.iter().map(segment).collect()
}
