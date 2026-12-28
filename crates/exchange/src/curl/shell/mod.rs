//! Split pasted text into commands, following the shell each command was written for.

mod ansi;
mod cmd;
mod cursor;
mod input;
mod unix;

use super::{is_curl, is_curl_exe};
use crate::Unreadable;

/// A command with all quotes removed.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Command {
    pub words: Vec<String>,
    /// Starting line, counted from 1.
    pub line: usize,
    /// The operator linking it to the previous command, such as `|` or `&&`. Empty when it stands alone.
    pub link: &'static str,
    pub input: Option<Input>,
    pub notes: Vec<String>,
}

/// What is fed to the command through standard input, which `-d @-` reads.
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

// Only look at lines that start a command, because later lines may be body content.
fn shell_of(text: &str) -> Shell {
    let starts = |line: &&str| line.split_whitespace().take(3).any(is_curl);
    for line in text.lines().map(str::trim_end).filter(starts) {
        // DevTools on Windows wraps every value in `^"`.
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

/// Text copied from a terminal has a prompt before the command, such as `$`, `an@may ~ %`, `PS C:\>`. Replace it
/// with spaces so line and column numbers do not change.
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

/// Gathers commands while reading.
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

    /// `link` is the operator linking to the next command.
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
                "output is not written to file {file}; after sending, save the response from the response pane"
            ));
        }
    }

    fn finish(mut self) -> Vec<Command> {
        self.end("");
        self.done
    }
}
