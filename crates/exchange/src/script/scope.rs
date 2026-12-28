//! Names the script declares itself belong to the user and are not renamed within their scope.

use std::{collections::HashMap, ops::Range};

use super::lexer::{Kind, Token};

pub(super) struct Code<'a> {
    pub source: &'a str,
    pub tokens: Vec<Token>,
    /// The closing position of each opening bracket, and the reverse.
    pairs: HashMap<usize, usize>,
}

impl<'a> Code<'a> {
    pub fn new(source: &'a str, tokens: Vec<Token>) -> Self {
        let mut code = Self {
            source,
            tokens,
            pairs: HashMap::new(),
        };
        let mut open = vec![];
        for at in 0..code.tokens.len() {
            match code.text(at) {
                "(" | "[" | "{" => open.push(at),
                ")" | "]" | "}" => {
                    if let Some(start) = open.pop() {
                        code.pairs.insert(start, at);
                        code.pairs.insert(at, start);
                    }
                }
                _ => {}
            }
        }
        code
    }

    /// Empty when `at` is outside.
    pub fn text(&self, at: usize) -> &'a str {
        let token = self.tokens.get(at);
        token.map_or("", |token| &self.source[token.at.clone()])
    }

    pub fn is_name(&self, at: usize) -> bool {
        self.tokens
            .get(at)
            .is_some_and(|one| one.kind == Kind::Name)
    }

    /// The bracket matching the one at `at`, or the end of the script when missing.
    pub fn pair(&self, at: usize) -> usize {
        self.pairs.get(&at).copied().unwrap_or(self.tokens.len())
    }

    /// Every declared name, with the range of pieces it shadows.
    pub fn declared(&self) -> Vec<(&'a str, Range<usize>)> {
        let mut found = vec![];
        for at in 0..self.tokens.len() {
            match self.text(at) {
                "const" | "let" | "var" => self.variables(at, &mut found),
                "function" | "class" if self.is_name(at + 1) => {
                    found.push((self.text(at + 1), self.block_around(at)));
                }
                "catch" if self.text(at + 1) == "(" => {
                    let body = self.pair(at + 1) + 1;
                    self.params(at + 1, body..self.pair(body), &mut found);
                }
                "=>" if at > 0 => {
                    let body = self.arrow_body(at + 1);
                    if self.text(at - 1) == ")" {
                        self.params(self.pair(at - 1), body, &mut found);
                    } else {
                        found.push((self.text(at - 1), body));
                    }
                }
                _ => {}
            }
            if self.text(at) == "function" {
                let open = if self.is_name(at + 1) { at + 2 } else { at + 1 };
                if self.text(open) == "(" {
                    let body = self.pair(open) + 1;
                    self.params(open, open..self.pair(body), &mut found);
                }
            }
        }
        found
    }

    /// The nearest `{ }` block around `at`, or the whole script.
    fn block_around(&self, at: usize) -> Range<usize> {
        let mut depth = 0;
        for start in (0..at).rev() {
            match self.text(start) {
                "}" => depth += 1,
                "{" if depth == 0 => return start..self.pair(start),
                "{" => depth -= 1,
                _ => {}
            }
        }
        0..self.tokens.len()
    }

    fn variables(&self, keyword: usize, found: &mut Vec<(&'a str, Range<usize>)>) {
        let in_for =
            keyword >= 2 && self.text(keyword - 1) == "(" && self.text(keyword - 2) == "for";
        let scope = match in_for {
            true => {
                let body = self.pair(keyword - 1) + 1;
                keyword..self.pair(body).max(body)
            }
            false => self.block_around(keyword),
        };
        let mut at = keyword + 1;
        loop {
            if matches!(self.text(at), "{" | "[") {
                let close = self.pair(at);
                self.pattern(at + 1..close, &scope, found);
                at = close + 1;
            } else if self.is_name(at) {
                found.push((self.text(at), scope.clone()));
                at += 1;
            } else {
                return;
            }
            // Skip the assigned value, up to the comma of the same statement.
            loop {
                match self.text(at) {
                    "," => break,
                    "" | ";" | ")" | "]" | "}" => return,
                    "(" | "[" | "{" => at = self.pair(at),
                    _ => {}
                }
                at += 1;
                let new_line = self.tokens.get(at).is_some_and(|one| one.starts_line);
                if new_line && matches!(self.text(at), "const" | "let" | "var") {
                    return;
                }
            }
            at += 1;
            let is_declarator = matches!(self.text(at), "{" | "[")
                || self.is_name(at) && matches!(self.text(at + 1), "=" | "," | ";");
            if !is_declarator {
                return;
            }
        }
    }

    /// Names in a destructuring pattern such as `{ a, b: c, ...d }`.
    fn pattern(
        &self,
        inside: Range<usize>,
        scope: &Range<usize>,
        found: &mut Vec<(&'a str, Range<usize>)>,
    ) {
        for at in inside {
            let is_key = self.text(at + 1) == ":";
            let is_default = at > 0 && matches!(self.text(at - 1), "=" | ".");
            if self.is_name(at) && !is_key && !is_default {
                found.push((self.text(at), scope.clone()));
            }
        }
    }

    fn params(&self, open: usize, body: Range<usize>, found: &mut Vec<(&'a str, Range<usize>)>) {
        let close = self.pair(open);
        self.pattern(
            open + 1..close.min(self.tokens.len()),
            &(open..body.end),
            found,
        );
    }

    /// The body of an arrow function starting at `at`.
    fn arrow_body(&self, at: usize) -> Range<usize> {
        if self.text(at) == "{" {
            return at..self.pair(at);
        }
        let mut end = at;
        while !matches!(self.text(end), "" | "," | ";" | ")" | "]" | "}") {
            if matches!(self.text(end), "(" | "[" | "{") {
                end = self.pair(end);
            }
            end += 1;
        }
        at..end
    }
}
