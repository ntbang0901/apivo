//! Find and replace: plain text or regular expressions, optionally ignoring case and Vietnamese diacritics.

mod fold;
mod machine;
mod parse;
mod program;

use std::{borrow::Cow, ops::Range};

use fold::{Fold, Folded};
use machine::Machine;
use program::Program;

/// What the user wants to find.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Query {
    pub text: String,
    /// Match case.
    pub case: bool,
    /// Match Vietnamese diacritics.
    pub marks: bool,
    /// Match whole words only.
    pub word: bool,
    pub regex: bool,
}

/// A regular expression written wrong.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct PatternError {
    pub message: String,
    /// Where the pattern is wrong, in characters from 0.
    pub at: usize,
}

/// The expression had to try too many ways on this text, so it stopped midway.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("this expression has to try too many possibilities")]
pub struct TooHard;

/// One match, as byte positions in the original text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub range: Range<usize>,
    /// Groups in parentheses, in the order of the opening ones. `None` is a group that did not take part.
    pub groups: Vec<Option<Range<usize>>>,
}

enum Way {
    Text(String),
    Pattern(Program),
}

pub struct Finder {
    way: Way,
    fold: Fold,
    word: bool,
}

impl Finder {
    pub fn new(query: &Query) -> Result<Self, PatternError> {
        let fold = Fold {
            case: query.case,
            marks: query.marks,
        };
        let way = if query.regex {
            let text: String = fold::letters(&query.text).map(|(_, c)| c).collect();
            Way::Pattern(program::compile(&text, fold)?)
        } else {
            Way::Text(fold.apply(&query.text).into_owned())
        };
        Ok(Self {
            way,
            fold,
            word: query.word,
        })
    }

    /// Every non-overlapping match, left to right. Empty matches are skipped.
    pub fn find(&self, text: &str) -> Result<Vec<Found>, TooHard> {
        let folded = self.fold.apply(text);
        let found = match &self.way {
            Way::Text(needle) => self.find_text(&folded, needle),
            Way::Pattern(program) => self.find_pattern(&folded, program)?,
        };
        if let (Cow::Owned(_), false) = (&folded, found.is_empty()) {
            return Ok(Folded::new(text, self.fold).restore(found));
        }
        Ok(found)
    }

    fn find_text(&self, text: &str, needle: &str) -> Vec<Found> {
        let mut found = vec![];
        let mut from = 0;
        while !needle.is_empty()
            && let Some(at) = text[from..].find(needle)
        {
            let range = from + at..from + at + needle.len();
            if self.is_allowed(text, &range) {
                from = range.end;
                found.push(Found {
                    range,
                    groups: vec![],
                });
            } else {
                from = next_char(text, range.start);
            }
        }
        found
    }

    fn find_pattern(&self, text: &str, program: &Program) -> Result<Vec<Found>, TooHard> {
        let mut machine = Machine::new(program, text);
        let mut found = vec![];
        let mut from = 0;
        while let Some(hit) = machine.next(from)? {
            if !hit.range.is_empty() && self.is_allowed(text, &hit.range) {
                from = hit.range.end;
                found.push(hit);
            } else if hit.range.start >= text.len() {
                break;
            } else {
                from = next_char(text, hit.range.start);
            }
        }
        Ok(found)
    }

    fn is_allowed(&self, text: &str, range: &Range<usize>) -> bool {
        !self.word || (is_edge(text, range.start) && is_edge(text, range.end))
    }

    /// The replacement for one match. Regular expressions understand `$1`, `$<name>`, `$&` and `$$`.
    pub fn replacement<'a>(&self, text: &str, found: &Found, with: &'a str) -> Cow<'a, str> {
        match &self.way {
            Way::Pattern(program) if with.contains('$') => {
                Cow::Owned(expand(text, found, with, &program.names))
            }
            _ => Cow::Borrowed(with),
        }
    }
}

fn expand(text: &str, found: &Found, with: &str, names: &[Option<String>]) -> String {
    let group = |index: usize| {
        let range = found.groups.get(index).cloned().flatten();
        range.map_or("", |range| &text[range])
    };
    let mut out = String::new();
    let mut rest = with;
    while let Some(at) = rest.find('$') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let digits = after.bytes().take(2).take_while(u8::is_ascii_digit).count();
        // `$10` is group 10 if there is one, otherwise group 1 followed by a 0.
        let number = (1..=digits).rev().find_map(|size| {
            let number: usize = after[..size].parse().ok()?;
            (1..=found.groups.len())
                .contains(&number)
                .then_some((number, size))
        });
        let named = after.strip_prefix('<').and_then(|name| {
            let name = &name[..name.find('>')?];
            let index = names
                .iter()
                .position(|known| known.as_deref() == Some(name))?;
            Some((index, name.len() + 2))
        });
        let used = if let Some((number, size)) = number {
            out.push_str(group(number - 1));
            size
        } else if let Some((index, size)) = named {
            out.push_str(group(index));
            size
        } else if after.starts_with('&') {
            out.push_str(&text[found.range.clone()]);
            1
        } else {
            out.push('$');
            usize::from(after.starts_with('$'))
        };
        rest = &after[used..];
    }
    out + rest
}

fn next_char(text: &str, at: usize) -> usize {
    at + text[at..].chars().next().map_or(1, char::len_utf8)
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The two sides of `at` do not belong to the same word.
fn is_edge(text: &str, at: usize) -> bool {
    let before = text[..at].chars().next_back().is_some_and(is_word);
    let after = text[at..].chars().next().is_some_and(is_word);
    !(before && after)
}
