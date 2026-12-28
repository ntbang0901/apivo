use crate::Problem;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Kind {
    Open,
    Close,
    Comma,
    Colon,
    /// A string, number, `true`, `{{variable}}`…
    Scalar,
    LineComment,
    BlockComment,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Token<'a> {
    pub kind: Kind,
    pub text: &'a str,
    pub at: usize,
    /// At the start of a line in the source.
    pub own_line: bool,
}

pub(super) struct Lexer<'a> {
    text: &'a str,
    at: usize,
}

impl<'a> Lexer<'a> {
    pub fn new(text: &'a str) -> Self {
        Self { text, at: 0 }
    }

    pub fn rewind(&mut self, at: usize) {
        self.at = at;
    }

    pub fn next(&mut self) -> Result<Option<Token<'a>>, Problem> {
        let bytes = self.text.as_bytes();
        let mut own_line = self.at == 0;
        while let Some(byte) = bytes.get(self.at).filter(|byte| byte.is_ascii_whitespace()) {
            own_line |= *byte == b'\n';
            self.at += 1;
        }
        let start = self.at;
        let Some(&first) = bytes.get(start) else {
            return Ok(None);
        };
        let (kind, end) = match first {
            b'{' if template(bytes, start).is_none() => (Kind::Open, start + 1),
            b'[' => (Kind::Open, start + 1),
            b'}' | b']' => (Kind::Close, start + 1),
            b',' => (Kind::Comma, start + 1),
            b':' => (Kind::Colon, start + 1),
            b'"' => (Kind::Scalar, self.string(start)?),
            b'/' if bytes.get(start + 1) == Some(&b'/') => {
                let rest = &self.text[start..];
                let line = rest.split('\n').next().unwrap_or(rest).trim_end();
                (Kind::LineComment, start + line.len())
            }
            b'/' if bytes.get(start + 1) == Some(&b'*') => {
                let Some(length) = self.text[start + 2..].find("*/") else {
                    return Err(Problem::at(
                        self.text,
                        start,
                        "this comment is never closed",
                    ));
                };
                (Kind::BlockComment, start + 2 + length + 2)
            }
            _ => (Kind::Scalar, scalar(bytes, start)),
        };
        self.at = end;
        Ok(Some(Token {
            kind,
            text: &self.text[start..end],
            at: start,
            own_line,
        }))
    }

    fn string(&self, start: usize) -> Result<usize, Problem> {
        let bytes = self.text.as_bytes();
        let mut at = start + 1;
        loop {
            match bytes.get(at) {
                Some(b'"') => return Ok(at + 1),
                Some(b'\\') if !matches!(bytes.get(at + 1), None | Some(b'\n')) => at += 2,
                None | Some(b'\n') => {
                    return Err(Problem::at(self.text, start, "this string is never closed"));
                }
                Some(_) => at += 1,
            }
        }
    }
}

/// Where the `{{name}}` starting at `start` ends.
fn template(bytes: &[u8], start: usize) -> Option<usize> {
    let rest = bytes[start..].strip_prefix(b"{{")?;
    let length = rest
        .iter()
        .position(|byte| matches!(byte, b'}' | b'{' | b'"' | b'\n'))?;
    (length > 0 && rest[length..].starts_with(b"}}")).then_some(start + 2 + length + 2)
}

fn scalar(bytes: &[u8], start: usize) -> usize {
    let mut at = start;
    while let Some(byte) = bytes.get(at) {
        if let Some(end) = template(bytes, at) {
            at = end;
            continue;
        }
        let is_comment = *byte == b'/' && matches!(bytes.get(at + 1), Some(b'/' | b'*'));
        if byte.is_ascii_whitespace() || b"{}[],:\"".contains(byte) || is_comment {
            break;
        }
        at += 1;
    }
    at
}
