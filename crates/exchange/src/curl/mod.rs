//! Đọc lệnh curl dán vào: từ tài liệu, từ DevTools của trình duyệt, từ log.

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

/// Các request đọc được từ một hay nhiều lệnh curl.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CurlRequests {
    pub requests: Vec<RequestDoc>,
    pub notes: Vec<Note>,
}

pub fn read_curl(text: &str) -> Result<CurlRequests, Unreadable> {
    let commands = shell::commands(text)?;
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
            _ => format!("lệnh {number}"),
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
        let nothing = || Unreadable::new("không thấy lệnh curl nào");
        return Err(failures.into_iter().next().unwrap_or_else(nothing));
    }
    Ok(found)
}

/// Phần đứng sau tên `curl`. `None` khi đây là lệnh khác.
fn arguments(command: &Command) -> Option<&[String]> {
    let is_before = |word: &str| {
        let is_prompt = word.ends_with(['$', '%', '#', '❯']);
        let assigns = word.split_once('=').is_some_and(|(name, _)| {
            !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_')
        });
        is_prompt || assigns || ["sudo", "time", "env", "command", "exec"].contains(&word)
    };
    let at = command.words.iter().position(|word| !is_before(word))?;
    let program = command.words[at].rsplit(['/', '\\']).next()?.to_lowercase();
    ["curl", "curl.exe"]
        .contains(&program.as_str())
        .then(|| &command.words[at + 1..])
}

fn left_out(command: &Command) -> String {
    // Dòng `TOKEN=…` thì phần sau dấu bằng có thể là bí mật, đừng nhắc lại.
    let name = command.words[0].split('=').next().unwrap_or_default();
    if command.link.is_empty() {
        format!(
            "bỏ qua dòng {}: {name} không phải là lệnh curl",
            command.line
        )
    } else {
        format!("không chạy phần sau: {} {name}", command.link)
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
        let mut lines = head.lines().map(str::trim_start);
        let first = lines.find(|line| !line.is_empty() && !line.starts_with('#'));
        first.is_some_and(|line| {
            let mut words = line.split_whitespace();
            let is_name = |word: &str| {
                let name = word.rsplit(['/', '\\']).next().unwrap_or(word);
                name.eq_ignore_ascii_case("curl") || name.eq_ignore_ascii_case("curl.exe")
            };
            // Trước tên lệnh có thể còn dấu nhắc, ví dụ `PS C:\>`.
            words.by_ref().take(3).any(is_name) && words.next().is_some() || line.ends_with('\\')
        })
    }

    fn read(&self, source: &Source, _: &Chosen, _: &dyn Beside) -> Result<Bundle, Unreadable> {
        let text = String::from_utf8_lossy(source.bytes);
        let CurlRequests { requests, notes } = read_curl(text.trim_start_matches('\u{feff}'))?;
        Ok(Bundle {
            requests,
            notes,
            ..Bundle::default()
        })
    }
}
