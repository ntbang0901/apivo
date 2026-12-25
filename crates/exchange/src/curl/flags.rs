//! Đọc các cờ của curl từ dòng lệnh.

mod table;

use crate::Unreadable;
use table::FLAGS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    /// Có phần tương ứng trong request; `request.rs` xử lý theo tên.
    Used,
    /// Chỉ đổi cách in ra, hoặc app vốn đã làm vậy.
    Quiet,
    /// Có ảnh hưởng tới request mà app chưa làm được. Lời nhắc trống thì dùng câu chung.
    Missing(&'static str),
}

struct Flag {
    long: &'static str,
    /// Trống khi không có dạng ngắn.
    short: &'static str,
    takes_value: bool,
    role: Role,
}

/// Một cờ đã đọc cùng giá trị của nó.
#[derive(Debug, PartialEq)]
pub(super) enum Argument {
    /// Có trong bảng, vai trò là `Used`.
    Flag(&'static str, String),
    Url(String),
    Note(String),
}

pub(super) fn arguments(words: &[String]) -> Result<Vec<Argument>, Unreadable> {
    let mut found = vec![];
    let mut words = words.iter();
    let mut flags_ended = false;
    while let Some(word) = words.next() {
        if flags_ended || !word.starts_with('-') || word == "-" {
            found.push(Argument::Url(word.clone()));
        } else if word == "--" {
            flags_ended = true;
        } else if let Some(name) = word.strip_prefix("--") {
            read_long(name, &mut words, &mut found)?;
        } else {
            read_short(&word[1..], &mut words, &mut found)?;
        }
    }
    Ok(found)
}

type Words<'a> = std::slice::Iter<'a, String>;

fn read_long(word: &str, words: &mut Words, found: &mut Vec<Argument>) -> Result<(), Unreadable> {
    let (name, attached) = match word.split_once('=') {
        Some((name, value)) => (name, Some(value)),
        None => (word, None),
    };
    let Some(flag) = by_name(name)? else {
        // `--no-location` là tắt `--location`, cũng là mặc định của curl.
        let is_off = name
            .strip_prefix("no-")
            .is_some_and(|name| matches!(by_name(name), Ok(Some(flag)) if !flag.takes_value));
        if !is_off {
            found.push(Argument::Note(format!("không biết cờ --{name}, đã bỏ qua")));
            let next = words.as_slice().first();
            // Không rõ cờ lạ có nhận giá trị không; chữ trông như địa chỉ thì vẫn là địa chỉ.
            if next.is_some_and(|next| !next.starts_with('-') && !next.contains("://")) {
                words.next();
            }
        }
        return Ok(());
    };
    let value = match (flag.takes_value, attached) {
        (false, _) => String::new(),
        (true, Some(value)) => value.to_owned(),
        (true, None) => following(&format!("--{}", flag.long), words)?,
    };
    push(flag, value, found);
    Ok(())
}

fn read_short(
    letters: &str,
    words: &mut Words,
    found: &mut Vec<Argument>,
) -> Result<(), Unreadable> {
    for (at, letter) in letters.char_indices() {
        let rest = &letters[at + letter.len_utf8()..];
        let is_it = |flag: &&Flag| flag.short.chars().eq([letter]);
        let Some(flag) = FLAGS.iter().find(is_it) else {
            found.push(Argument::Note(format!(
                "không biết cờ -{letter}, đã bỏ qua"
            )));
            continue;
        };
        if !flag.takes_value {
            push(flag, String::new(), found);
            continue;
        }
        let value = if rest.is_empty() {
            following(&format!("-{letter}"), words)?
        } else {
            rest.to_owned()
        };
        push(flag, value, found);
        break;
    }
    Ok(())
}

fn following(flag: &str, words: &mut Words) -> Result<String, Unreadable> {
    words
        .next()
        .cloned()
        .ok_or_else(|| Unreadable::new(format!("sau {flag} phải có giá trị")))
}

fn push(flag: &Flag, value: String, found: &mut Vec<Argument>) {
    match flag.role {
        Role::Used => found.push(Argument::Flag(flag.long, value)),
        Role::Quiet => {}
        Role::Missing("") => {
            let text = format!("app chưa có phần tương ứng với --{}", flag.long);
            found.push(Argument::Note(text));
        }
        Role::Missing(why) => {
            found.push(Argument::Note(format!("bỏ qua --{}: {why}", flag.long)));
        }
    }
}

/// curl nhận tên cờ viết tắt, miễn là phần đã viết không trùng với hai cờ.
fn by_name(name: &str) -> Result<Option<&'static Flag>, Unreadable> {
    if let Some(flag) = FLAGS.iter().find(|flag| flag.long == name) {
        return Ok(Some(flag));
    }
    let mut like = FLAGS
        .iter()
        .filter(|flag| !name.is_empty() && flag.long.starts_with(name));
    match (like.next(), like.next()) {
        (Some(first), Some(second)) => Err(Unreadable::new(format!(
            "--{name} viết tắt chưa đủ để biết là --{} hay --{}",
            first.long, second.long
        ))),
        (found, _) => Ok(found),
    }
}
