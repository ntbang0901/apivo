//! Read curl's flags from the command line.

mod table;

use crate::Unreadable;
use table::FLAGS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    /// Has a counterpart in the request; `request.rs` handles it by name.
    Used,
    /// Only changes how output is printed, or the app already behaves that way.
    Quiet,
    /// Affects the request but the app cannot do it yet. An empty note means the generic message.
    Missing(&'static str),
}

struct Flag {
    long: &'static str,
    /// Empty when there is no short form.
    short: &'static str,
    takes_value: bool,
    role: Role,
}

/// One flag read, with its value.
#[derive(Debug, PartialEq)]
pub(super) enum Argument {
    /// In the table, with the role `Used`.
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
        // `--no-location` turns off `--location`, which is curl's default anyway.
        let is_off = name
            .strip_prefix("no-")
            .is_some_and(|name| matches!(by_name(name), Ok(Some(flag)) if !flag.takes_value));
        if !is_off {
            found.push(Argument::Note(format!("unknown flag --{name}, ignored")));
            let next = words.as_slice().first();
            // Unknown whether a strange flag takes a value; text that looks like an address is still the address.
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
            found.push(Argument::Note(format!("unknown flag -{letter}, ignored")));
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
        .ok_or_else(|| Unreadable::new(format!("{flag} must be followed by a value")))
}

fn push(flag: &Flag, value: String, found: &mut Vec<Argument>) {
    match flag.role {
        Role::Used => found.push(Argument::Flag(flag.long, value)),
        Role::Quiet => {}
        Role::Missing("") => {
            let text = format!("the app has nothing matching --{}", flag.long);
            found.push(Argument::Note(text));
        }
        Role::Missing(why) => {
            found.push(Argument::Note(format!("ignored --{}: {why}", flag.long)));
        }
    }
}

/// curl accepts abbreviated flag names, as long as what is written does not match two flags.
fn by_name(name: &str) -> Result<Option<&'static Flag>, Unreadable> {
    if let Some(flag) = FLAGS.iter().find(|flag| flag.long == name) {
        return Ok(Some(flag));
    }
    let mut like = FLAGS
        .iter()
        .filter(|flag| !name.is_empty() && flag.long.starts_with(name));
    match (like.next(), like.next()) {
        (Some(first), Some(second)) => Err(Unreadable::new(format!(
            "--{name} is too short to tell whether it means --{} or --{}",
            first.long, second.long
        ))),
        (found, _) => Ok(found),
    }
}
