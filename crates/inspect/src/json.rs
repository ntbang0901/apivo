//! Formats JSON token by token, without reading it into values. So large numbers are not rounded, duplicate
//! keys are not lost, and a body with `{{variables}}` or comments can still be formatted.

mod lexer;
mod locate;
mod node;
mod scan;

use lexer::{Kind, Lexer, Token};
pub use locate::{Located, Segment, locate};
pub(crate) use node::{DEEPEST, unquote};
pub use node::{Node, Value, parse};
pub use scan::has_many;
pub(crate) use scan::is_deeper_than;

use crate::{DEEPEST_INDENT, Problem, position};

pub fn pretty(text: &str, indent: &str) -> Result<String, Problem> {
    let mut writer = Writer::new(text.len(), indent);
    lay_out(text, &mut writer)?.finish()?;
    Ok(writer.out)
}

/// Like [`pretty`] but for the start of a truncated document: stops at the incomplete part and returns what was written.
pub fn pretty_head(text: &str, indent: &str) -> String {
    let mut writer = Writer::new(text.len(), indent);
    // An incomplete end is expected for the start of a document.
    let _ = lay_out(text, &mut writer);
    writer.out
}

fn lay_out<'a>(text: &'a str, writer: &mut Writer<'_>) -> Result<Grammar<'a>, Problem> {
    let mut grammar = Grammar::new(text);
    let mut lexer = Lexer::new(text);
    while let Some(token) = lexer.next()? {
        grammar.accept(&token)?;
        writer.write(&token, grammar.is_root());
    }
    Ok(grammar)
}

/// What is expected next inside a pair of brackets.
#[derive(Clone, Copy, PartialEq)]
enum Wait {
    Item,
    Key,
    Colon,
    /// The value after the colon.
    Value,
    Comma,
}

struct Frame<'a> {
    open: Token<'a>,
    wait: Wait,
}

impl Frame<'_> {
    fn start(open: &Token<'_>) -> Wait {
        if open.text == "{" {
            Wait::Key
        } else {
            Wait::Item
        }
    }
}

/// Only checks the errors that would make line breaking meaningless, and points at the exact place.
struct Grammar<'a> {
    text: &'a str,
    frames: Vec<Frame<'a>>,
}

impl<'a> Grammar<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            text,
            frames: Vec::new(),
        }
    }

    fn is_root(&self) -> bool {
        self.frames.is_empty()
    }

    fn fail<T>(&self, token: &Token<'_>, message: impl Into<String>) -> Result<T, Problem> {
        Err(Problem::at(self.text, token.at, message))
    }

    fn accept(&mut self, token: &Token<'a>) -> Result<(), Problem> {
        let wait = self.frames.last().map(|frame| frame.wait);
        let next = match (token.kind, wait) {
            (Kind::LineComment | Kind::BlockComment, _) => return Ok(()),
            (Kind::Close, _) => return self.close(token),
            (Kind::Comma, None) => return self.fail(token, "unexpected comma"),
            (Kind::Colon, None) => return self.fail(token, "unexpected colon"),
            (Kind::Open, None) => {
                self.open(token);
                return Ok(());
            }
            (Kind::Scalar, None) => return Ok(()),
            (Kind::Colon, Some(Wait::Colon)) => Wait::Value,
            (Kind::Colon, Some(_)) => return self.fail(token, "unexpected colon"),
            (_, Some(Wait::Colon)) => return self.fail(token, "missing colon"),
            (Kind::Comma, Some(Wait::Comma)) => self
                .frames
                .last()
                .map_or(Wait::Item, |frame| Frame::start(&frame.open)),
            (Kind::Comma, Some(_)) => return self.fail(token, "missing value"),
            (_, Some(Wait::Comma)) => return self.fail(token, "missing comma"),
            (Kind::Open, Some(Wait::Key)) => return self.fail(token, "missing field name"),
            (Kind::Scalar, Some(Wait::Key)) => Wait::Colon,
            (Kind::Open | Kind::Scalar, Some(_)) => Wait::Comma,
        };
        if let Some(frame) = self.frames.last_mut() {
            frame.wait = next;
        }
        if token.kind == Kind::Open {
            self.open(token);
        }
        Ok(())
    }

    fn open(&mut self, token: &Token<'a>) {
        self.frames.push(Frame {
            wait: Frame::start(token),
            open: *token,
        });
    }

    fn close(&mut self, token: &Token<'a>) -> Result<(), Problem> {
        let Some(Frame { open, wait }) = self.frames.pop() else {
            return self.fail(token, format!("unexpected {}", token.text));
        };
        let needed = if open.text == "{" { "}" } else { "]" };
        if token.text != needed {
            let (line, _) = position(self.text, open.at);
            let message = format!(
                "{needed} is expected to close the {} on line {line}",
                open.text
            );
            return self.fail(token, message);
        }
        match wait {
            Wait::Colon => self.fail(token, "missing colon"),
            Wait::Value => self.fail(token, "missing value"),
            _ => Ok(()),
        }
    }

    fn finish(&self) -> Result<(), Problem> {
        match self.frames.last() {
            Some(Frame { open, .. }) => {
                self.fail(open, format!("this {} is never closed", open.text))
            }
            None => Ok(()),
        }
    }
}

/// The space before the next token.
#[derive(Clone, Copy, PartialEq)]
enum Gap {
    None,
    Space,
    Line,
}

struct Writer<'a> {
    out: String,
    indent: &'a str,
    depth: usize,
    gap: Gap,
    last: Option<Kind>,
}

impl<'a> Writer<'a> {
    fn new(size: usize, indent: &'a str) -> Self {
        Self {
            out: String::with_capacity(size + size / 2),
            indent,
            depth: 0,
            gap: Gap::None,
            last: None,
        }
    }

    /// `at_root` means that after this token no bracket is open anymore.
    fn write(&mut self, token: &Token<'_>, at_root: bool) {
        let between_values = if at_root { Gap::Line } else { Gap::None };
        match token.kind {
            Kind::LineComment | Kind::BlockComment => self.comment(token),
            Kind::Close => {
                self.depth -= 1;
                let is_empty = self.last == Some(Kind::Open);
                self.put(token, if is_empty { Gap::None } else { Gap::Line });
                self.gap = between_values;
            }
            Kind::Comma => {
                self.put(token, Gap::None);
                self.gap = Gap::Line;
            }
            Kind::Colon => {
                self.put(token, Gap::None);
                self.gap = Gap::Space;
            }
            Kind::Open => {
                self.put(token, self.gap);
                self.depth += 1;
                self.gap = Gap::Line;
            }
            Kind::Scalar => {
                self.put(token, self.gap);
                self.gap = between_values;
            }
        }
    }

    fn put(&mut self, token: &Token<'_>, gap: Gap) {
        let after_block_comment = self.last == Some(Kind::BlockComment) && token.own_line;
        // Text written on the same line as a `//` would become part of the comment.
        let must_break = self.last == Some(Kind::LineComment) || after_block_comment;
        match gap {
            _ if self.out.is_empty() => {}
            Gap::Line => self.line(),
            _ if must_break => self.line(),
            Gap::Space => self.out.push(' '),
            Gap::None => {}
        }
        self.out.push_str(token.text);
        self.last = Some(token.kind);
    }

    fn comment(&mut self, token: &Token<'_>) {
        if !self.out.is_empty() {
            if token.own_line || self.last == Some(Kind::LineComment) {
                self.line();
                self.gap = Gap::Line;
            } else {
                self.out.push(' ');
            }
        }
        self.out.push_str(token.text);
        if token.kind == Kind::LineComment {
            self.gap = Gap::Line;
        } else if self.gap == Gap::None {
            self.gap = Gap::Space;
        }
        self.last = Some(token.kind);
    }

    fn line(&mut self) {
        self.out.push('\n');
        for _ in 0..self.depth.min(DEEPEST_INDENT) {
            self.out.push_str(self.indent);
        }
    }
}
