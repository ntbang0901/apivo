//! Read pasted curl commands: from documentation, browser DevTools or logs.

mod address;
mod auth;
mod body;
mod flags;
mod form;
mod multipart;
mod request;
mod shell;
#[cfg(test)]
mod tests;

use s1post_store::RequestDoc;

use crate::{Beside, Bundle, Chosen, Format, Note, Source, Unreadable};
use shell::Command;

/// Requests read from one or more curl commands.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CurlRequests {
    pub requests: Vec<RequestDoc>,
    pub notes: Vec<Note>,
}

pub fn read_curl(text: &str) -> Result<CurlRequests, Unreadable> {
    let commands = shell::commands(text.trim_start_matches('\u{feff}'))?;
    let count = commands
        .iter()
        .filter(|one| arguments(one).is_some())
        .count();
    let mut found = CurlRequests::default();
    let mut failures = vec![];
    let mut number = 0;
    for command in &commands {
        let place = |number: usize| match count {
            0 | 1 => String::new(),
            _ => format!("command {number}"),
        };
        let Some(words) = arguments(command) else {
            found.notes.push(Note {
                place: place(number.max(1)),
                text: left_out(command),
            });
            continue;
        };
        number += 1;
        let mut notes = command.notes.clone();
        match request::read(words, command.input.as_ref(), &mut notes) {
            Ok(requests) => found.requests.extend(requests),
            Err(mut problem) => {
                problem.at = problem.at.or(Some((command.line, 1)));
                notes = vec![problem.message.clone()];
                failures.push(problem);
            }
        }
        found.notes.extend(notes.into_iter().map(|text| Note {
            place: place(number),
            text,
        }));
    }
    if found.requests.is_empty() {
        let nothing = || Unreadable::new("no curl command found");
        return Err(failures.into_iter().next().unwrap_or_else(nothing));
    }
    Ok(found)
}

/// What follows the name `curl`. `None` when this is another command.
fn arguments(command: &Command) -> Option<&[String]> {
    let is_before = |word: &str| {
        let assigns = word.split_once('=').is_some_and(|(name, _)| {
            !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_')
        });
        const LEADING: [&str; 7] = ["sudo", "time", "env", "command", "exec", "do", "then"];
        assigns || LEADING.contains(&word)
    };
    let at = command.words.iter().position(|word| !is_before(word))?;
    is_curl(&command.words[at]).then(|| &command.words[at + 1..])
}

/// Program name, possibly with a path.
fn is_curl(word: &str) -> bool {
    let name = word.rsplit(['/', '\\']).next().unwrap_or(word);
    name.eq_ignore_ascii_case("curl") || is_curl_exe(name)
}

fn is_curl_exe(word: &str) -> bool {
    let name = word.rsplit(['/', '\\']).next().unwrap_or(word);
    name.eq_ignore_ascii_case("curl.exe")
}

fn left_out(command: &Command) -> String {
    // In a `TOKEN=…` line what follows the equals sign may be a secret, do not repeat it.
    let name = command.words[0].split('=').next().unwrap_or_default();
    if command.link.is_empty() {
        format!(
            "skipped line {}: {name} is not a curl command",
            command.line
        )
    } else {
        format!("did not run what follows: {} {name}", command.link)
    }
}

pub(crate) struct Curl;

impl Format for Curl {
    fn id(&self) -> &'static str {
        "curl"
    }

    fn name(&self) -> &'static str {
        "cURL"
    }

    fn recognizes(&self, source: &Source) -> bool {
        let head = source.head();
        let lines = head.lines().map(str::trim);
        let mut words = vec![];
        for line in lines.skip_while(|line| line.is_empty() || line.starts_with('#')) {
            // A long command often breaks right after its name.
            let unfinished = line.strip_suffix('\\');
            words.extend(unfinished.unwrap_or(line).split_whitespace());
            if unfinished.is_none() {
                break;
            }
        }
        // A prompt may precede the command name, such as `PS C:\>`.
        let at = words.iter().take(3).position(|word| is_curl(word));
        at.is_some_and(|at| at + 1 < words.len())
    }

    fn read(&self, source: &Source, _: &Chosen, _: &dyn Beside) -> Result<Bundle, Unreadable> {
        let text = String::from_utf8_lossy(source.bytes);
        let CurlRequests { requests, notes } = read_curl(&text)?;
        Ok(Bundle {
            requests,
            notes,
            ..Bundle::default()
        })
    }
}
