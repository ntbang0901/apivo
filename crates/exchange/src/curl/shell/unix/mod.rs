//! Cách viết của bash và zsh, và của PowerShell vì hai bên gần giống nhau.

mod expansion;

use super::{Command, Commands, ansi, cursor::Cursor, input::Document};
use crate::Unreadable;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Dialect {
    Unix,
    PowerShell,
}

pub(super) fn split(text: &str, dialect: Dialect) -> Result<Vec<Command>, Unreadable> {
    let mut lexer = Lexer::new(text, dialect);
    lexer.run()?;
    Ok(lexer.out.finish())
}

pub(super) struct Lexer {
    pub(super) source: Cursor,
    dialect: Dialect,
    pub(super) out: Commands,
    /// Các đoạn `<<EOF` đã gặp, nội dung nằm từ dòng sau.
    pub(super) documents: Vec<Document>,
}

const UNCLOSED: &str = "dấu nháy mở ở đây mà không thấy dấu đóng";
const SEPARATORS: [char; 5] = ['&', ';', '|', '<', '>'];

impl Lexer {
    pub(super) fn new(text: &str, dialect: Dialect) -> Self {
        Self {
            source: Cursor::new(text),
            dialect,
            out: Commands::default(),
            documents: vec![],
        }
    }

    fn escape(&self) -> char {
        match self.dialect {
            Dialect::Unix => '\\',
            Dialect::PowerShell => '`',
        }
    }

    fn run(&mut self) -> Result<(), Unreadable> {
        while let Some(c) = self.source.peek() {
            if self.source.take_continuation(self.escape()) {
                self.skip_second_prompt();
                continue;
            }
            match c {
                '\n' => {
                    self.source.next();
                    self.read_documents()?;
                    self.out.end("");
                }
                c if c.is_whitespace() => drop(self.source.next()),
                '#' => drop(self.source.take_while(|c| c != '\n')),
                '>' | '<' if self.placeholder().is_none() => self.redirect()?,
                '&' if self.source.ahead(1) == Some('>') => {
                    self.source.next();
                    self.redirect()?;
                }
                '|' => {
                    self.source.take_while(|c| c == '|' || c == '&');
                    self.out.end("|");
                }
                '&' | ';' | '(' | ')' => {
                    let is_and = self.source.take("&&");
                    if !is_and {
                        self.source.next();
                    }
                    self.out.end(if is_and { "&&" } else { "" });
                }
                _ => self.command_word()?,
            }
        }
        Ok(())
    }

    /// Chép từ cửa sổ dòng lệnh thì đầu dòng nối tiếp còn dấu nhắc `>`.
    fn skip_second_prompt(&mut self) {
        let mut ahead = self.source.clone();
        ahead.take_while(|c| c == ' ');
        if ahead.take("> ") {
            self.source = ahead;
        }
    }

    fn command_word(&mut self) -> Result<(), Unreadable> {
        let line = self.source.line();
        let (word, bare) = self.word()?;
        let names_a_handle = bare && !word.is_empty() && word.chars().all(|c| c.is_ascii_digit());
        if !(names_a_handle && matches!(self.source.peek(), Some('<' | '>'))) {
            self.out.word(word, line);
        }
        Ok(())
    }

    /// Một từ, và từ đó có hoàn toàn không dùng nháy không.
    pub(super) fn word(&mut self) -> Result<(String, bool), Unreadable> {
        let mut word = String::new();
        let mut bare = true;
        while let Some(c) = self.source.peek() {
            if self.source.take_continuation(self.escape()) {
                continue;
            }
            match c {
                c if c.is_whitespace() => break,
                '&' if self.is_inside_url(&word) => {
                    self.source.next();
                    word.push('&');
                    self.out.note(
                        "địa chỉ không nằm trong dấu nháy nên shell sẽ cắt ở dấu &; \
                         ở đây lấy cả địa chỉ",
                    );
                }
                '<' if let Some(name) = self.placeholder() => {
                    self.source.take(&name);
                    word += &name;
                }
                c if SEPARATORS.contains(&c) => break,
                '\'' | '"' => {
                    bare = false;
                    if c == '"' {
                        word += &self.quoted()?;
                    } else {
                        word += &self.single('\'')?;
                    }
                }
                // Trang web và trình soạn văn bản hay tự đổi nháy thẳng thành nháy cong.
                '“' | '‘' if word.is_empty() => {
                    bare = false;
                    word += &self.single(if c == '“' { '”' } else { '’' })?;
                }
                '$' if self.dialect == Dialect::Unix && self.source.ahead(1) == Some('\'') => {
                    bare = false;
                    self.source.next();
                    let start = self.source.clone();
                    self.source.next();
                    word += &ansi::read(&mut self.source).ok_or_else(|| start.error(UNCLOSED))?;
                }
                '$' if self.dialect == Dialect::Unix && self.source.ahead(1) == Some('"') => {
                    bare = false;
                    self.source.next();
                    word += &self.quoted()?;
                }
                '$' => self.dollar(&mut word)?,
                c if c == self.escape() => {
                    self.source.next();
                    word.extend(self.source.next());
                }
                '`' => self.backticks(&mut word)?,
                c => {
                    self.source.next();
                    word.push(c);
                }
            }
        }
        if self.dialect == Dialect::PowerShell {
            // PowerShell cũ làm mất dấu nháy kép khi gọi chương trình, nên người ta phải viết `\"`.
            word = word.replace("\\\"", "\"");
        }
        Ok((word, bare))
    }

    /// Chỗ phải điền viết trong tài liệu, ví dụ `<id>`.
    fn placeholder(&self) -> Option<String> {
        let mut ahead = self.source.clone();
        let is_open = ahead.take("<");
        let name = ahead.take_while(|c| c.is_alphanumeric() || c == '_' || c == '-');
        (is_open && !name.is_empty() && ahead.take(">")).then(|| format!("<{name}>"))
    }

    fn is_inside_url(&self, word: &str) -> bool {
        let goes_on = |c: char| c.is_alphanumeric() || "%_-[{$".contains(c);
        word.contains('?') && self.source.ahead(1).is_some_and(goes_on)
    }

    /// Đứng ở dấu mở. Bên trong không có ký tự nào đặc biệt.
    fn single(&mut self, close: char) -> Result<String, Unreadable> {
        let start = self.source.clone();
        self.source.next();
        let mut text = String::new();
        while let Some(c) = self.source.next() {
            if c != close {
                text.push(c);
            } else if self.dialect == Dialect::PowerShell && self.source.take("'") {
                text.push('\'');
            } else {
                return Ok(text);
            }
        }
        Err(start.error(UNCLOSED))
    }

    /// Đứng ở dấu nháy kép mở ra.
    fn quoted(&mut self) -> Result<String, Unreadable> {
        let start = self.source.clone();
        self.source.next();
        let mut text = String::new();
        loop {
            text += &self.until(Some('"'))?;
            if self.source.next().is_none() {
                return Err(start.error(UNCLOSED));
            }
            if self.dialect == Dialect::Unix || !self.source.take("\"") {
                return Ok(text);
            }
            text.push('"');
        }
    }

    /// Đọc tới trước `close`, hoặc tới hết khi `close` trống.
    pub(super) fn until(&mut self, close: Option<char>) -> Result<String, Unreadable> {
        let mut text = String::new();
        while let Some(c) = self.source.peek().filter(|c| Some(*c) != close) {
            match c {
                c if c == self.escape() => self.escaped(&mut text, close.is_some()),
                '$' => self.dollar(&mut text)?,
                '`' => self.backticks(&mut text)?,
                c => {
                    self.source.next();
                    text.push(c);
                }
            }
        }
        Ok(text)
    }

    /// Ký tự được bảo vệ. Trong đoạn `<<EOF` thì dấu nháy không có gì đặc biệt, nên `\"` giữ nguyên.
    fn escaped(&mut self, text: &mut String, in_quotes: bool) {
        let mark = self.escape();
        self.source.next();
        let Some(c) = self.source.next() else {
            text.push(mark);
            return;
        };
        match (self.dialect, c) {
            (_, '\n') => {}
            (Dialect::Unix, '$' | '`' | '\\') => text.push(c),
            (Dialect::Unix, '"') if in_quotes => text.push(c),
            (Dialect::Unix, _) => text.extend([mark, c]),
            (Dialect::PowerShell, 'n') => text.push('\n'),
            (Dialect::PowerShell, 'r') => text.push('\r'),
            (Dialect::PowerShell, 't') => text.push('\t'),
            (Dialect::PowerShell, _) => text.push(c),
        }
    }
}
