//! The syntax of `cmd.exe`. A command goes through two layers: `cmd` removes `^`, then the program splits arguments
//! by the rules of the Windows C library.

use super::{Command, Commands};

/// A character after the first layer. `plain` is one that no longer means anything special to `cmd`.
type Mark = (char, bool);

pub(super) fn split(text: &str) -> Vec<Command> {
    let marks = without_carets(text);
    let mut out = Commands::default();
    let mut word: Option<String> = None;
    let mut quoted = false;
    let mut line = 1;
    let mut at = 0;
    while let Some(&(c, plain)) = marks.get(at) {
        at += 1;
        line += usize::from(c == '\n');
        match c {
            '\\' => {
                let more = marks[at..].iter().take_while(|(c, _)| *c == '\\').count();
                let count = more + 1;
                at += more;
                let before_quote = marks.get(at).is_some_and(|(c, _)| *c == '"');
                let word = word.get_or_insert_default();
                // A backslash is only special right before a quote.
                word.push_str(&"\\".repeat(if before_quote { count / 2 } else { count }));
                if before_quote && count % 2 == 1 {
                    word.push('"');
                    at += 1;
                }
            }
            '"' if quoted && marks.get(at).is_some_and(|(c, _)| *c == '"') => {
                word.get_or_insert_default().push('"');
                at += 1;
            }
            '"' => {
                quoted = !quoted;
                word.get_or_insert_default();
            }
            _ if quoted => word.get_or_insert_default().push(c),
            '\n' if !plain => {
                finish_word(&mut out, &mut word, line - 1);
                out.end("");
            }
            '&' | '|' if !plain => {
                finish_word(&mut out, &mut word, line);
                at += usize::from(marks.get(at) == Some(&(c, plain)));
                out.end(if c == '&' { "&&" } else { "|" });
            }
            '>' | '<' if !plain => {
                let is_handle = word
                    .as_deref()
                    .is_some_and(|word| word == "1" || word == "2");
                if is_handle {
                    word = None;
                }
                finish_word(&mut out, &mut word, line);
                let target = target(&marks, &mut at);
                if c == '>' && !target.is_empty() && !target.starts_with('&') {
                    out.writes_to(&target);
                }
            }
            c if c.is_whitespace() => finish_word(&mut out, &mut word, line),
            c => word.get_or_insert_default().push(c),
        }
    }
    finish_word(&mut out, &mut word, line);
    out.finish()
}

fn finish_word(out: &mut Commands, word: &mut Option<String>, line: usize) {
    if let Some(word) = word.take() {
        out.word(word, line);
    }
}

/// The file name following a redirection mark.
fn target(marks: &[Mark], at: &mut usize) -> String {
    let mut name = String::new();
    while let Some(&(c, _)) = marks.get(*at) {
        let is_space = c.is_whitespace();
        if is_space && (!name.is_empty() || c == '\n') {
            break;
        }
        if !is_space && c != '"' && c != '>' {
            name.push(c);
        }
        *at += 1;
    }
    name
}

fn without_carets(text: &str) -> Vec<Mark> {
    let mut marks = vec![];
    let mut quoted = false;
    let mut chars = text.chars().filter(|c| *c != '\r').peekable();
    while let Some(c) = chars.next() {
        match c {
            '^' if !quoted => {
                let mut rest = chars.clone();
                let blanks = rest
                    .by_ref()
                    .take_while(|c| matches!(c, ' ' | '\t'))
                    .count();
                let after = chars.clone().nth(blanks);
                if matches!(after, Some('\n') | None) {
                    // Line continuation. The first character of the next line loses its special meaning, so two consecutive line
                    // breaks are one real line break inside the value.
                    for _ in 0..=blanks {
                        chars.next();
                    }
                }
                if let Some(c) = chars.next() {
                    marks.push((c, true));
                }
            }
            '"' => {
                quoted = !quoted;
                marks.push((c, false));
            }
            '\n' => {
                quoted = false;
                marks.push((c, false));
            }
            c => marks.push((c, quoted)),
        }
    }
    marks
}
