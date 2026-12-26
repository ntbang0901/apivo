//! Tách chữ dán vào thành từng lệnh, theo cách của shell mà lệnh đó được viết cho.

mod ansi;
mod cmd;
mod cursor;
mod input;
mod unix;

use super::{is_curl, is_curl_exe};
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
    let text = without_prompts(text);
    match shell_of(&text) {
        Shell::Cmd => Ok(cmd::split(&text)),
        Shell::Pwsh => unix::split(&text, unix::Dialect::PowerShell),
        Shell::Bash => unix::split(&text, unix::Dialect::Unix),
    }
}

enum Shell {
    Bash,
    Cmd,
    Pwsh,
}

/// Chỉ xem những dòng mở đầu một lệnh, vì các dòng sau có thể là nội dung của body.
fn shell_of(text: &str) -> Shell {
    let starts = |line: &&str| line.split_whitespace().take(3).any(is_curl);
    for line in text.lines().map(str::trim_end).filter(starts) {
        // DevTools bản Windows bọc mọi giá trị trong `^"`.
        if line.ends_with('^') || line.contains(" ^\"") && !line.contains('\'') {
            return Shell::Cmd;
        }
        if line.ends_with(" `") {
            return Shell::Pwsh;
        }
        if line.ends_with('\\') {
            return Shell::Bash;
        }
        if line.split_whitespace().any(is_curl_exe) {
            let quoted_once = text.contains('\'');
            return if quoted_once { Shell::Pwsh } else { Shell::Cmd };
        }
    }
    Shell::Bash
}

/// Chép từ cửa sổ dòng lệnh thì trước tên lệnh còn dấu nhắc, ví dụ `$`, `an@may ~ %`, `PS C:\>`. Thay
/// bằng dấu cách để số dòng và số cột không đổi.
fn without_prompts(text: &str) -> String {
    let clean = |line: &str| {
        let mut names = line.match_indices("curl").take(3).map(|(at, _)| at);
        match names.find(|at| is_prompt(&line[..*at])) {
            Some(at) => " ".repeat(line[..at].chars().count()) + &line[at..],
            None => line.to_owned(),
        }
    };
    text.split('\n').map(clean).collect::<Vec<_>>().join("\n")
}

fn is_prompt(text: &str) -> bool {
    let text = text.trim();
    if text.starts_with('#') || text.contains(['\'', '"']) {
        return false;
    }
    let is_windows = text.starts_with("PS ") || text.get(1..3) == Some(":\\");
    let is_unix = text.contains('@') || !text.contains(char::is_whitespace);
    is_windows && text.ends_with('>')
        || is_unix && text.ends_with(['$', '%', '#', '❯'])
        || text.starts_with('➜')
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
