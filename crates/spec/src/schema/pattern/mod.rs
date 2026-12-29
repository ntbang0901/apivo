//! Regular expressions as JavaScript reads them, both to match text and to build matching text.

mod parse;
mod run;

use parse::Parser;
use run::{MOST_STEPS, Run};

/// A pattern like `[a-z]{1,60000}` does not need text that long.
const MOST_REPEATS: usize = 10_000;
/// Repeats inside repeats multiply, so the parts built for one example are counted too.
const MOST_PARTS: usize = 50_000;

pub struct Pattern {
    root: Re,
    ignores_case: bool,
}

enum Re {
    One(Set),
    All(Vec<Re>),
    Any(Vec<Re>),
    Repeat(Box<Re>, usize, usize),
    Start,
    End,
    /// `true` means at a word boundary.
    Edge(bool),
    Look {
        inside: Box<Re>,
        ahead: bool,
        wanted: bool,
    },
}

struct Set {
    items: Vec<Item>,
    is_negated: bool,
}

#[derive(Clone, Copy)]
enum Item {
    Range(char, char),
    Class(fn(char) -> bool, bool),
}

impl Set {
    fn has(&self, c: char) -> bool {
        let inside = self.items.iter().any(|item| match item {
            Item::Range(from, to) => (*from..=*to).contains(&c),
            Item::Class(test, wanted) => test(c) == *wanted,
        });
        inside != self.is_negated
    }
}

impl Pattern {
    /// `None` when part of the pattern is not understood.
    pub fn parse(text: &str) -> Option<Self> {
        let mut text = text;
        let mut ignores_case = false;
        // Some copy the JavaScript notation as is, `/^a$/i`.
        if let Some((inside, flags)) = text
            .strip_prefix('/')
            .and_then(|rest| rest.rsplit_once('/'))
            && flags.chars().all(|c| "gimsuy".contains(c))
        {
            text = inside;
            ignores_case = flags.contains('i');
        }
        if let Some(rest) = text.strip_prefix("(?i)") {
            text = rest;
            ignores_case = true;
        }
        let mut parser = Parser {
            chars: text.chars().collect(),
            at: 0,
            depth: 0,
        };
        let root = parser.any()?;
        (parser.at == parser.chars.len()).then_some(Self { root, ignores_case })
    }

    pub fn matches(&self, text: &str) -> bool {
        let chars: Vec<char> = text.chars().collect();
        let mut run = Run {
            chars: &chars,
            steps: 0,
            depth: 0,
            ignores_case: self.ignores_case,
        };
        (0..=chars.len()).any(|start| run.go(&self.root, start, &mut |_, _| true))
            || run.steps > MOST_STEPS
    }

    /// Text matching the pattern within the allowed length. Different `turn`s try to give different text.
    pub fn example(&self, least: usize, most: usize, turn: usize) -> Option<String> {
        let extras = [0, 1, 2, 3, 5, 8, 16, 32, 64];
        let extras = extras
            .into_iter()
            .chain((0..=4).map(|fixed| least.saturating_sub(fixed)))
            .chain([least / 2, least.div_ceil(3)])
            .filter(|extra| *extra <= least.max(3));
        for extra in extras {
            for branch in 0..6 {
                let mut text = String::new();
                let mut left = MOST_PARTS;
                build(&self.root, extra, branch, turn, &mut left, &mut text)?;
                let length = text.chars().count();
                if (least..=most).contains(&length) && self.matches(&text) {
                    return Some(text);
                }
            }
        }
        None
    }
}

/// `None` when some part matches no character. Stops early, leaving the text unfinished, once `left` runs out.
fn build(
    re: &Re,
    extra: usize,
    branch: usize,
    turn: usize,
    left: &mut usize,
    text: &mut String,
) -> Option<()> {
    *left = left.saturating_sub(1);
    match re {
        Re::One(set) => text.push(pick(set, turn)?),
        Re::All(items) => {
            for item in items {
                build(item, extra, branch, turn, left, text)?;
            }
        }
        Re::Any(branches) => {
            let chosen = &branches[(branch + turn) % branches.len()];
            build(chosen, extra, branch, turn, left, text)?;
        }
        Re::Repeat(inside, least, most) => {
            let times = (least + extra).min(*most).min(MOST_REPEATS);
            for _ in 0..times {
                if *left == 0 {
                    break;
                }
                build(inside, extra, branch, turn, left, text)?;
            }
        }
        Re::Start | Re::End | Re::Edge(_) | Re::Look { .. } => {}
    }
    Some(())
}

/// Prefer readable letters and digits.
fn pick(set: &Set, turn: usize) -> Option<char> {
    let common = ('a'..='z').chain('A'..='Z').chain('0'..='9');
    let common = common.chain("-_. /:@#+=,;!?()[]{}*&%$~\"'\\|<>^`".chars());
    let mut good = common.filter(|c| set.has(*c));
    let first = good.next();
    if turn > 0
        && let Some(other) = good.nth(turn - 1)
    {
        return Some(other);
    }
    first.or_else(|| {
        set.items.iter().find_map(|item| match item {
            Item::Range(from, _) if set.has(*from) => Some(*from),
            _ => None,
        })
    })
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matches(pattern: &str, text: &str) -> bool {
        Pattern::parse(pattern).unwrap().matches(text)
    }

    #[test]
    fn common_patterns_match_as_in_javascript() {
        for (pattern, good, bad) in [
            ("^[a-z]{2,3}$", "ab", "abcd"),
            ("b", "abc", "ac"),
            (r"^\d{3}-\d{4}$", "123-4567", "1234567"),
            (r"^(foo|bar)+$", "foobar", "foobaz"),
            (r"^[^\s@]+@[^\s@]+\.[a-z]+$", "a@b.vn", "a b@c.vn"),
            (r"^(?!0)\d+$", "10", "01"),
            (r"^(?=.*[A-Z]).{3,}$", "abC", "abc"),
            (r"^\p{L}+$", "Đơn", "a1"),
            (r"^[\w.-]+$", "a_b.c-d", "a/b"),
            (r"^\u0041\x42$", "AB", "ab"),
            ("^a{,3}$", "aa", "aaaa"),
            ("^{a}$", "{a}", "a"),
            ("/^abc$/i", "ABC", "abd"),
            (r"^\S(?:.*\S)?$", "a b", " a"),
        ] {
            assert!(matches(pattern, good), "{pattern} must match {good}");
            assert!(!matches(pattern, bad), "{pattern} must not match {bad}");
        }
    }

    #[test]
    fn an_example_fits_the_pattern_and_the_length() {
        for (pattern, least, most) in [
            ("^[a-z]+$", 5, 10),
            (r"^\+?[1-9]\d{1,14}$", 0, 100),
            (r"^arn:aws:[a-z]+:\d{12}:.*$", 0, 200),
            ("^(DE|FR)[0-9]{9}$", 0, 11),
            ("^v[0-9a-f]+$", 40, 40),
            (r"^[^/]+/[^/]+$", 8, 20),
            (r"^(?!x)[a-z]{3}$", 0, 3),
            (r"[\u4e00-\u9fa5]", 0, 3),
        ] {
            let text = Pattern::parse(pattern)
                .unwrap()
                .example(least, most, 0)
                .unwrap_or_else(|| panic!("{pattern}"));
            assert!(matches(pattern, &text), "{pattern}: {text}");
            assert!((least..=most).contains(&text.chars().count()), "{text}");
        }
    }

    #[test]
    fn what_is_not_understood_is_admitted() {
        for pattern in [
            r"(a)\1",
            "[[:alpha:]]",
            "(",
            "[a",
            "*",
            "(?>a)",
            r"\p{Greek}",
        ] {
            assert!(Pattern::parse(pattern).is_none(), "{pattern}");
        }
    }

    #[test]
    fn a_pattern_that_never_ends_is_given_up() {
        let start = std::time::Instant::now();
        let text = "a".repeat(40) + "!";
        assert!(matches("^(a+)+$", &text));
        assert!(matches("^(a*)*b?$", &"a".repeat(5000)));
        assert!(start.elapsed().as_secs() < 5);
    }
}
