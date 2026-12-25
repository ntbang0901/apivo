//! Tách chữ dán vào thành từng lệnh, theo cách của shell mà lệnh đó được viết cho.

mod ansi;
mod cmd;
mod cursor;
mod input;
mod unix;

use crate::Unreadable;

/// Một lệnh đã bỏ hết dấu nháy.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Command {
    pub words: Vec<String>,
    /// Dòng bắt đầu, tính từ 1.
    pub line: usize,
    /// Dấu nối với lệnh đứng ngay trước, ví dụ `|` hay `&&`. Trống khi lệnh đứng riêng.
    pub link: &'static str,
    pub input: Option<Input>,
    pub notes: Vec<String>,
}

/// Thứ được đưa vào lệnh qua cổng vào chuẩn, nơi `-d @-` đọc.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Input {
    Text(String),
    File(String),
}

pub(super) fn commands(text: &str) -> Result<Vec<Command>, Unreadable> {
    let text = without_windows_prompts(text);
    let ends_with = |mark: char| text.lines().any(|line| line.trim_end().ends_with(mark));
    let named_exe = text.contains("curl.exe");
    // DevTools bản Windows bọc mọi giá trị trong `^"`.
    if ends_with('^') || text.contains(" ^\"") {
        return Ok(cmd::split(&text));
    }
    if ends_with('`') || named_exe && text.contains('\'') {
        return unix::split(&text, unix::Dialect::PowerShell);
    }
    if named_exe {
        return Ok(cmd::split(&text));
    }
    unix::split(&text, unix::Dialect::Unix)
}

/// Dấu nhắc của Windows kết thúc bằng `>`, vốn là dấu ghi ra file. Thay bằng dấu cách để số dòng và
/// số cột không đổi.
fn without_windows_prompts(text: &str) -> String {
    let clean = |line: &str| {
        let is_prompt = line.starts_with("PS ") || line.get(1..3) == Some(":\\");
        let end = line
            .find('>')
            .filter(|at| is_prompt && line[at + 1..].trim_start().starts_with("curl"));
        match end {
            Some(at) => " ".repeat(line[..=at].chars().count()) + &line[at + 1..],
            None => line.to_owned(),
        }
    };
    text.split('\n').map(clean).collect::<Vec<_>>().join("\n")
}

/// Gom các lệnh trong lúc đọc.
#[derive(Default)]
struct Commands {
    done: Vec<Command>,
    current: Command,
}

impl Commands {
    fn word(&mut self, word: String, line: usize) {
        if self.current.words.is_empty() {
            self.current.line = line;
        }
        self.current.words.push(word);
    }

    /// `link` là dấu nối với lệnh đứng sau.
    fn end(&mut self, link: &'static str) {
        let next = Command {
            link,
            ..Command::default()
        };
        let command = std::mem::replace(&mut self.current, next);
        if !command.words.is_empty() {
            self.done.push(command);
        }
    }

    fn note(&mut self, text: impl Into<String>) {
        let text = text.into();
        if !self.current.notes.contains(&text) {
            self.current.notes.push(text);
        }
    }

    fn writes_to(&mut self, file: &str) {
        let is_nowhere = ["/dev/null", "nul", "$null"]
            .iter()
            .any(|name| file.eq_ignore_ascii_case(name));
        if !is_nowhere {
            self.note(format!(
                "không ghi kết quả ra file {file}; gửi xong thì lưu response từ khung kết quả"
            ));
        }
    }

    fn finish(mut self) -> Vec<Command> {
        self.end("");
        self.done
    }
}
