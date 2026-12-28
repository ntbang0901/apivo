//! Split JavaScript into pieces good enough to rename things without touching strings, comments or regular
//! expressions.

use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Name,
    /// Strings, numbers, regular expressions, and the text parts of template strings.
    Literal,
    Punct,
}

#[derive(Clone, Debug)]
pub(crate) struct Token {
    pub kind: Kind,
    pub at: Range<usize>,
    /// At the start of a line: JavaScript may read it as a new statement.
    pub starts_line: bool,
}

/// Longer operators come first so `=>` is not read as `=` then `>`.
const LONG: [&str; 20] = [
    ">>>=", "...", "===", "!==", "**=", "<<=", ">>=", "&&=", "||=", "??=", "=>", "==", "!=", "<=",
    ">=", "&&", "||", "??", "?.", "++",
];

/// After these words a `/` opens a regular expression rather than a division.
const BEFORE_REGEX: [&str; 12] = [
    "return",
    "typeof",
    "instanceof",
    "in",
    "of",
    "new",
    "delete",
    "void",
    "throw",
    "case",
    "yield",
    "await",
];

pub(crate) fn tokens(source: &str) -> Vec<Token> {
    Lexer {
        source,
        at: 0,
        found: vec![],
        templates: vec![],
        braces: 0,
        starts_line: true,
    }
    .run()
}

struct Lexer<'a> {
    source: &'a str,
    at: usize,
    found: Vec<Token>,
    /// Brace depth at each opening `${`, to know which `}` returns to the template string.
    templates: Vec<usize>,
    braces: usize,
    starts_line: bool,
}

impl Lexer<'_> {
    fn run(mut self) -> Vec<Token> {
        while let Some(first) = self.rest().chars().next() {
            let start = self.at;
            let rest = self.rest();
            if first.is_whitespace() {
                self.starts_line |= first == '\n';
                self.at += first.len_utf8();
            } else if rest.starts_with("//") {
                self.at += rest.find('\n').unwrap_or(rest.len());
            } else if let Some(inside) = rest.strip_prefix("/*") {
                let length = inside.find("*/").map_or(inside.len(), |end| end + 2);
                self.starts_line |= inside[..length].contains('\n');
                self.at += 2 + length;
            } else if first == '"' || first == '\'' {
                self.quoted(first);
                self.push(Kind::Literal, start);
            } else if first == '`' || first == '}' && self.templates.last() == Some(&self.braces) {
                if first == '}' {
                    self.templates.pop();
                }
                self.template();
                self.push(Kind::Literal, start);
            } else if first == '/' && self.regex_may_start() {
                self.regex();
                self.push(Kind::Literal, start);
            } else if is_name(first) {
                let length = rest.find(|c| !is_name(c)).unwrap_or(rest.len());
                self.at += length;
                let kind = match first.is_ascii_digit() {
                    true => Kind::Literal,
                    false => Kind::Name,
                };
                self.push(kind, start);
            } else {
                let long = LONG.iter().find(|one| rest.starts_with(**one));
                self.at += long.map_or(first.len_utf8(), |one| one.len());
                match first {
                    '{' => self.braces += 1,
                    '}' => self.braces = self.braces.saturating_sub(1),
                    _ => {}
                }
                self.push(Kind::Punct, start);
            }
        }
        self.found
    }

    fn rest(&self) -> &str {
        &self.source[self.at..]
    }

    fn push(&mut self, kind: Kind, start: usize) {
        self.found.push(Token {
            kind,
            at: start..self.at,
            starts_line: std::mem::take(&mut self.starts_line),
        });
    }

    fn quoted(&mut self, quote: char) {
        let mut letters = self.source[self.at + 1..].char_indices();
        while let Some((at, letter)) = letters.next() {
            if letter == '\\' {
                letters.next();
            } else if letter == quote || letter == '\n' {
                self.at += 1 + at + letter.len_utf8();
                return;
            }
        }
        self.at = self.source.len();
    }

    /// From the current `` ` `` or `}` to the next `` ` `` or `${`.
    fn template(&mut self) {
        let mut letters = self.source[self.at + 1..].char_indices().peekable();
        while let Some((at, letter)) = letters.next() {
            match letter {
                '\\' => {
                    letters.next();
                }
                '`' => {
                    self.at += 2 + at;
                    return;
                }
                '$' if letters.peek().is_some_and(|(_, next)| *next == '{') => {
                    self.templates.push(self.braces);
                    self.at += 3 + at;
                    return;
                }
                _ => {}
            }
        }
        self.at = self.source.len();
    }

    fn regex_may_start(&self) -> bool {
        let Some(last) = self.found.last() else {
            return true;
        };
        let text = &self.source[last.at.clone()];
        match last.kind {
            Kind::Name => BEFORE_REGEX.contains(&text),
            // A template part stopping at `${` is followed by the start of an expression.
            Kind::Literal => text.ends_with("${"),
            Kind::Punct => !matches!(text, ")" | "]" | "}"),
        }
    }

    fn regex(&mut self) {
        let mut in_class = false;
        let mut letters = self.source[self.at + 1..].char_indices();
        while let Some((at, letter)) = letters.next() {
            match letter {
                '\\' => {
                    letters.next();
                }
                '[' => in_class = true,
                ']' => in_class = false,
                '/' if !in_class => {
                    self.at += 2 + at;
                    let flags = self.rest().find(|c| !is_name(c));
                    self.at += flags.unwrap_or(self.rest().len());
                    return;
                }
                '\n' => break,
                _ => {}
            }
        }
        // If it cannot be closed, this is a division.
        self.at += 1;
    }
}

fn is_name(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_' || letter == '$'
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pieces(source: &str) -> Vec<&str> {
        let found = tokens(source);
        found.iter().map(|one| &source[one.at.clone()]).collect()
    }

    #[test]
    fn strings_comments_and_expressions_are_kept_whole() {
        assert_eq!(
            pieces("a('bru.x', `é ${b.c} 😀`, /\\/*[/]/g) // res.status\n/* req */"),
            [
                "a",
                "(",
                "'bru.x'",
                ",",
                "`é ${",
                "b",
                ".",
                "c",
                "} 😀`",
                ",",
                "/\\/*[/]/g",
                ")"
            ]
        );
        assert_eq!(pieces("x = a / 2 / b"), ["x", "=", "a", "/", "2", "/", "b"]);
        assert_eq!(pieces("o = {a: `${ {b: 1}.b }`}").len(), 15);
    }

    #[test]
    fn broken_source_ends_without_trouble() {
        for source in ["'", "`${", "/*", "a = /x", "\\", "é\\😀", "`}${"] {
            tokens(source);
        }
    }
}
