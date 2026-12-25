//! Những gì đi vào và đi ra ngoài một lệnh: `< file`, `> file`, `<<EOF`.

use super::{
    Input,
    unix::{Dialect, Lexer},
};
use crate::Unreadable;

/// Một đoạn `<<EOF` đã gặp, nội dung nằm từ dòng sau.
pub(super) struct Document {
    end: String,
    /// Dấu kết thúc có nháy thì `$biến` bên trong giữ nguyên.
    literal: bool,
    /// `<<-` bỏ các tab ở đầu dòng.
    indented: bool,
}

impl Lexer {
    /// Đứng ở dấu `<` hoặc `>`.
    pub(super) fn redirect(&mut self) -> Result<(), Unreadable> {
        if self.source.take("<<<") {
            let text = self.target()?.0;
            self.out.current.input = Some(Input::Text(text + "\n"));
            return Ok(());
        }
        if self.source.take("<<") {
            let indented = self.source.take("-");
            let (end, bare) = self.target()?;
            self.documents.push(Document {
                end,
                literal: !bare,
                indented,
            });
            return Ok(());
        }
        let inward = self.source.peek() == Some('<');
        self.source.take_while(|c| "<>|".contains(c));
        if self.source.take("&") {
            self.source.take_while(|c| c.is_ascii_digit() || c == '-');
            return Ok(());
        }
        let (file, _) = self.target()?;
        if file.is_empty() {
            return Ok(());
        }
        if inward {
            self.out.current.input = Some(Input::File(file));
        } else {
            self.out.writes_to(&file);
        }
        Ok(())
    }

    fn target(&mut self) -> Result<(String, bool), Unreadable> {
        self.source.take_while(|c| c == ' ' || c == '\t');
        self.word()
    }

    /// Đứng ở đầu dòng ngay sau lệnh.
    pub(super) fn read_documents(&mut self) -> Result<(), Unreadable> {
        for document in std::mem::take(&mut self.documents) {
            let start = self.source.clone();
            let mut text = String::new();
            loop {
                if self.source.peek().is_none() {
                    let message = format!("không thấy dòng {} kết thúc đoạn này", document.end);
                    return Err(start.error(message));
                }
                let mut line = self.source.take_while(|c| c != '\n');
                self.source.next();
                if document.indented {
                    line = line.trim_start_matches('\t').to_owned();
                }
                if line == document.end {
                    break;
                }
                text += &line;
                text.push('\n');
            }
            if !document.literal {
                text = self.filled(&text)?;
            }
            self.out.current.input = Some(Input::Text(text));
        }
        Ok(())
    }

    /// Thay `$biến` như trong nháy kép.
    fn filled(&mut self, text: &str) -> Result<String, Unreadable> {
        let mut inner = Lexer::new(text, Dialect::Unix);
        let filled = inner.until(None)?;
        for note in std::mem::take(&mut inner.out.current.notes) {
            self.out.note(note);
        }
        Ok(filled)
    }
}
