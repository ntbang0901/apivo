pub(super) mod curl;
pub(super) mod httpie;
pub(super) mod s1post;
pub(super) mod wget;

use super::{
    code::Code,
    option::{choice, toggle},
    quote,
};
use crate::{Chosen, OptionSpec};

const MULTI_LINE: OptionSpec = toggle("multiLine", true);
const LONG_FLAGS: OptionSpec = toggle("longFlags", true);
const QUOTES: OptionSpec = choice("quotes", "single", &["single", "double"]);

/// The shell the command will be pasted into: it decides both quoting and line continuation.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Terminal {
    #[default]
    Posix,
    Cmd,
    PowerShell,
}

impl Terminal {
    fn goes_on(self) -> &'static str {
        match self {
            Self::Posix => " \\",
            Self::Cmd => " ^",
            Self::PowerShell => " `",
        }
    }
}

/// A terminal command. Each item is on its own line when the user chooses multiple lines.
struct Command {
    items: Vec<String>,
    long: bool,
    double: bool,
    terminal: Terminal,
    /// Continuation lines sit flush left instead of indented.
    flush: bool,
}

impl Command {
    fn new(name: &str, chosen: &Chosen) -> Self {
        Self {
            items: vec![name.to_owned()],
            long: chosen.toggle("longFlags"),
            double: chosen.choice("quotes") == "double",
            terminal: Terminal::Posix,
            flush: false,
        }
    }

    fn quote(&self, text: &str) -> String {
        match self.terminal {
            Terminal::Posix => {}
            Terminal::Cmd => return quote::cmd(text),
            Terminal::PowerShell => return quote::powershell(text),
        }
        if self.double {
            quote::shell_double(text)
        } else {
            quote::shell(text)
        }
    }

    /// Text of plain characters only is left unquoted for readability.
    fn word(&self, text: &str) -> String {
        let plain = |c: char| c.is_ascii_alphanumeric() || "-_./:".contains(c);
        if !text.is_empty() && text.chars().all(plain) {
            text.to_owned()
        } else {
            self.quote(text)
        }
    }

    fn flag<'a>(&self, long: &'a str, short: &'a str) -> &'a str {
        if self.long { long } else { short }
    }

    /// Appended to the first line, next to the command name.
    fn head(&mut self, text: &str) {
        self.items[0].push(' ');
        self.items[0].push_str(text);
    }

    fn push(&mut self, item: impl Into<String>) {
        self.items.push(item.into());
    }

    fn option(&mut self, long: &str, short: &str, value: &str) {
        let item = format!("{} {}", self.flag(long, short), self.quote(value));
        self.items.push(item);
    }

    /// Flag and value joined with an equals sign.
    fn joined(&mut self, flag: &str, value: &str) {
        let item = format!("{flag}={}", self.quote(value));
        self.items.push(item);
    }

    fn write(&self, chosen: &Chosen, code: &mut Code) {
        let text = if chosen.toggle("multiLine") {
            let goes_on = self.terminal.goes_on();
            if self.flush {
                self.items.join(&format!("{goes_on}\n"))
            } else {
                code.hang(&self.items, goes_on)
            }
        } else {
            self.items.join(" ")
        };
        code.line(text);
    }
}
