use std::rc::Rc;

use crate::Unreadable;

/// The current position in a piece of text.
#[derive(Clone)]
pub(super) struct Cursor {
    /// Shared, because every quote remembers where it was opened.
    chars: Rc<[char]>,
    at: usize,
    line: usize,
    column: usize,
}

impl Cursor {
    pub fn new(text: &str) -> Self {
        Self {
            chars: text.chars().filter(|c| *c != '\r').collect(),
            at: 0,
            line: 1,
            column: 1,
        }
    }

    pub fn peek(&self) -> Option<char> {
        self.ahead(0)
    }

    pub fn ahead(&self, count: usize) -> Option<char> {
        self.chars.get(self.at + count).copied()
    }

    pub fn next(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.at += 1;
        if c == '\n' {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }
        Some(c)
    }

    /// Step over `text` if it is right here.
    pub fn take(&mut self, text: &str) -> bool {
        let here = text
            .chars()
            .enumerate()
            .all(|(index, c)| self.ahead(index) == Some(c));
        if here {
            for _ in text.chars() {
                self.next();
            }
        }
        here
    }

    pub fn take_while(&mut self, wanted: impl Fn(char) -> bool) -> String {
        let mut taken = String::new();
        while let Some(c) = self.peek().filter(|c| wanted(*c)) {
            taken.push(c);
            self.next();
        }
        taken
    }

    /// Step over the line continuation `mark`. Text copied from web pages often has a space after it.
    pub fn take_continuation(&mut self, mark: char) -> bool {
        if self.peek() != Some(mark) {
            return false;
        }
        let mut ahead = 1;
        while matches!(self.ahead(ahead), Some(' ' | '\t')) {
            ahead += 1;
        }
        if !matches!(self.ahead(ahead), Some('\n') | None) {
            return false;
        }
        for _ in 0..=ahead {
            self.next();
        }
        true
    }

    pub fn line(&self) -> usize {
        self.line
    }

    pub fn error(&self, message: impl Into<String>) -> Unreadable {
        Unreadable {
            at: Some((self.line, self.column)),
            ..Unreadable::new(message)
        }
    }
}
