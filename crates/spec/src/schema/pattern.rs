//! Biểu thức chính quy như JavaScript hiểu, vừa để so chữ vừa để dựng một chữ khớp với nó.

/// Quá số bước này thì mẫu thuộc loại chạy mãi không xong, coi như khớp.
const MOST_STEPS: usize = 200_000;
/// Mỗi bước đi sâu thêm một tầng gọi hàm, nên phải dừng trước khi tràn ngăn xếp.
const DEEPEST_RUN: usize = 800;
/// Mẫu dạng `[a-z]{1,60000}` không cần dựng chữ dài tới mức đó.
const MOST_REPEATS: usize = 10_000;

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
    /// `true` là đứng ở ranh giới của một từ.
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
    /// `None` khi mẫu có phần chưa hiểu.
    pub fn parse(text: &str) -> Option<Self> {
        let mut text = text;
        let mut ignores_case = false;
        // Có nơi chép nguyên cách viết của JavaScript, `/^a$/i`.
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

    /// Một chữ khớp với mẫu và dài trong khoảng cho phép. `turn` khác nhau thì cố cho ra chữ khác nhau.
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
                build(&self.root, extra, branch, turn, &mut text)?;
                let length = text.chars().count();
                if (least..=most).contains(&length) && self.matches(&text) {
                    return Some(text);
                }
            }
        }
        None
    }
}

struct Run<'t> {
    chars: &'t [char],
    steps: usize,
    depth: usize,
    ignores_case: bool,
}

type Next<'n> = &'n mut dyn FnMut(&mut Run, usize) -> bool;

impl Run<'_> {
    fn go(&mut self, re: &Re, at: usize, next: Next) -> bool {
        self.steps += 1;
        if self.depth > DEEPEST_RUN {
            self.steps = MOST_STEPS + 1;
        }
        if self.steps > MOST_STEPS {
            return false;
        }
        self.depth += 1;
        let found = self.step(re, at, next);
        self.depth -= 1;
        found
    }

    fn step(&mut self, re: &Re, at: usize, next: Next) -> bool {
        match re {
            Re::One(set) => {
                let Some(c) = self.chars.get(at).copied() else {
                    return false;
                };
                let other = |c: char| {
                    let mut lower = c.to_lowercase();
                    let lower = lower.next().unwrap_or(c);
                    let upper = c.to_uppercase().next().unwrap_or(c);
                    set.has(lower) || set.has(upper)
                };
                (set.has(c) || self.ignores_case && other(c)) && next(self, at + 1)
            }
            Re::All(items) => self.sequence(items, at, next),
            Re::Any(branches) => branches.iter().any(|branch| self.go(branch, at, next)),
            Re::Repeat(inside, least, most) => self.repeat(inside, *least, *most, at, next),
            Re::Start => at == 0 && next(self, at),
            Re::End => at == self.chars.len() && next(self, at),
            Re::Edge(wanted) => {
                let is_word = |at: Option<usize>| {
                    let c = at.and_then(|at| self.chars.get(at));
                    c.is_some_and(|c| is_word(*c))
                };
                let edge = is_word(at.checked_sub(1)) != is_word(Some(at));
                edge == *wanted && next(self, at)
            }
            Re::Look {
                inside,
                ahead,
                wanted,
            } => {
                let found = if *ahead {
                    self.go(inside, at, &mut |_, _| true)
                } else {
                    (0..=at).any(|start| self.go(inside, start, &mut |_, end| end == at))
                };
                found == *wanted && next(self, at)
            }
        }
    }

    fn sequence(&mut self, items: &[Re], at: usize, next: Next) -> bool {
        match items.split_first() {
            None => next(self, at),
            Some((first, rest)) => self.go(first, at, &mut |run, at| run.sequence(rest, at, next)),
        }
    }

    fn repeat(&mut self, inside: &Re, least: usize, most: usize, at: usize, next: Next) -> bool {
        // Lặp một ký tự thì đi bằng vòng lặp, để chữ dài không làm tràn ngăn xếp.
        if matches!(inside, Re::One(_)) {
            let mut end = at;
            while end - at < most && self.go(inside, end, &mut |_, _| true) {
                end += 1;
            }
            while end >= at + least {
                if next(self, end) {
                    return true;
                }
                if end == at {
                    break;
                }
                end -= 1;
            }
            return false;
        }
        let more = most > 0
            && self.go(inside, at, &mut |run, end| {
                (end > at || least > 0)
                    && run.repeat(inside, least.saturating_sub(1), most - 1, end, next)
            });
        more || least == 0 && next(self, at)
    }
}

/// `None` khi có phần không ký tự nào khớp được.
fn build(re: &Re, extra: usize, branch: usize, turn: usize, text: &mut String) -> Option<()> {
    match re {
        Re::One(set) => text.push(pick(set, turn)?),
        Re::All(items) => {
            for item in items {
                build(item, extra, branch, turn, text)?;
            }
        }
        Re::Any(branches) => {
            let chosen = &branches[(branch + turn) % branches.len()];
            build(chosen, extra, branch, turn, text)?;
        }
        Re::Repeat(inside, least, most) => {
            let times = (least + extra).min(*most).min(MOST_REPEATS);
            for _ in 0..times {
                build(inside, extra, branch, turn, text)?;
            }
        }
        Re::Start | Re::End | Re::Edge(_) | Re::Look { .. } => {}
    }
    Some(())
}

/// Ưu tiên chữ và số dễ đọc.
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

fn is_digit(c: char) -> bool {
    c.is_ascii_digit()
}

fn is_line_end(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

struct Parser {
    chars: Vec<char>,
    at: usize,
    depth: usize,
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn eat(&mut self, text: &str) -> bool {
        let wanted: Vec<char> = text.chars().collect();
        let is_here = self.chars[self.at..].starts_with(&wanted);
        if is_here {
            self.at += wanted.len();
        }
        is_here
    }

    fn any(&mut self) -> Option<Re> {
        self.depth += 1;
        if self.depth > 50 {
            return None;
        }
        let mut branches = vec![self.all()?];
        while self.eat("|") {
            branches.push(self.all()?);
        }
        self.depth -= 1;
        Some(match branches.len() {
            1 => branches.remove(0),
            _ => Re::Any(branches),
        })
    }

    fn all(&mut self) -> Option<Re> {
        let mut items = vec![];
        while let Some(c) = self.peek().filter(|c| !matches!(c, '|' | ')')) {
            self.at += 1;
            let one = match c {
                '^' => Re::Start,
                '$' => Re::End,
                '.' => Re::One(Set {
                    items: vec![Item::Class(is_line_end, false)],
                    is_negated: false,
                }),
                '(' => self.group()?,
                '[' => Re::One(self.set()?),
                '\\' => self.escape()?,
                '*' | '+' | '?' => return None,
                c => single(c),
            };
            items.push(self.repeated(one)?);
        }
        Some(Re::All(items))
    }

    fn repeated(&mut self, one: Re) -> Option<Re> {
        let start = self.at;
        let (least, most) = match self.peek() {
            Some('*') => (0, usize::MAX),
            Some('+') => (1, usize::MAX),
            Some('?') => (0, 1),
            Some('{') => {
                self.at += 1;
                match self.bounds() {
                    Some(bounds) => {
                        self.at -= 1;
                        bounds
                    }
                    // `{` không theo sau bởi số lần thì là một ký tự thường.
                    None => {
                        self.at = start;
                        return Some(one);
                    }
                }
            }
            _ => return Some(one),
        };
        self.at += 1;
        // Lặp ít hay lặp nhiều trước chỉ đổi thứ tự thử.
        let _ = self.eat("?") || self.eat("+");
        Some(Re::Repeat(Box::new(one), least, most))
    }

    fn bounds(&mut self) -> Option<(usize, usize)> {
        let rest = &self.chars[self.at..];
        let end = rest.iter().position(|c| *c == '}')?;
        let text: String = rest[..end].iter().collect();
        self.at += end + 1;
        let (least, most) = text.split_once(',').unwrap_or((&text, &text));
        let least = match least.trim() {
            "" => 0,
            text => text.parse().ok()?,
        };
        let most = match most.trim() {
            "" => usize::MAX,
            text => text.parse().ok()?,
        };
        (least <= most).then_some((least, most))
    }

    fn group(&mut self) -> Option<Re> {
        let look = |ahead, wanted| Some((ahead, wanted));
        let look = if self.eat("?=") {
            look(true, true)
        } else if self.eat("?!") {
            look(true, false)
        } else if self.eat("?<=") {
            look(false, true)
        } else if self.eat("?<!") {
            look(false, false)
        } else {
            if self.eat("?<") || self.eat("?P<") {
                while self.peek()? != '>' {
                    self.at += 1;
                }
                self.at += 1;
            } else if !self.eat("?:") && self.peek() == Some('?') {
                return None;
            }
            None
        };
        let inside = self.any()?;
        self.eat(")").then_some(())?;
        Some(match look {
            Some((ahead, wanted)) => Re::Look {
                inside: Box::new(inside),
                ahead,
                wanted,
            },
            None => inside,
        })
    }

    fn escape(&mut self) -> Option<Re> {
        match self.peek()? {
            'b' => {
                self.at += 1;
                Some(Re::Edge(true))
            }
            'B' => {
                self.at += 1;
                Some(Re::Edge(false))
            }
            // Nhắc lại nhóm đã khớp.
            '1'..='9' => None,
            // Đầu và cuối chuỗi trong các ngôn ngữ khác.
            'A' => {
                self.at += 1;
                Some(Re::Start)
            }
            'z' | 'Z' => {
                self.at += 1;
                Some(Re::End)
            }
            _ => Some(Re::One(Set {
                items: vec![self.escaped()?],
                is_negated: false,
            })),
        }
    }

    /// Phần đứng sau dấu `\`, dùng được cả trong lẫn ngoài ngoặc vuông.
    fn escaped(&mut self) -> Option<Item> {
        let c = self.peek()?;
        self.at += 1;
        let only = |c| Some(Item::Range(c, c));
        match c {
            'd' => Some(Item::Class(is_digit, true)),
            'D' => Some(Item::Class(is_digit, false)),
            'w' => Some(Item::Class(is_word, true)),
            'W' => Some(Item::Class(is_word, false)),
            's' => Some(Item::Class(char::is_whitespace, true)),
            'S' => Some(Item::Class(char::is_whitespace, false)),
            'n' => only('\n'),
            'r' => only('\r'),
            't' => only('\t'),
            'f' => only('\u{c}'),
            'v' => only('\u{b}'),
            '0' => only('\0'),
            'x' => self.code(2),
            'u' if self.eat("{") => {
                let end = self.chars[self.at..].iter().position(|c| *c == '}')?;
                let code = self.code(end)?;
                self.at += 1;
                Some(code)
            }
            'u' => self.code(4),
            'p' | 'P' => self.property(c == 'p'),
            c => only(c),
        }
    }

    fn code(&mut self, length: usize) -> Option<Item> {
        let digits: String = self.chars.get(self.at..self.at + length)?.iter().collect();
        self.at += length;
        let c = char::from_u32(u32::from_str_radix(&digits, 16).ok()?)?;
        Some(Item::Range(c, c))
    }

    fn property(&mut self, wanted: bool) -> Option<Item> {
        let name: String = if self.eat("{") {
            let end = self.chars[self.at..].iter().position(|c| *c == '}')?;
            let name = self.chars[self.at..self.at + end].iter().collect();
            self.at += end + 1;
            name
        } else {
            self.at += 1;
            self.chars.get(self.at - 1)?.to_string()
        };
        let test: fn(char) -> bool = match name.as_str() {
            "L" | "Letter" | "Alphabetic" => char::is_alphabetic,
            "Lu" | "Uppercase" => char::is_uppercase,
            "Ll" | "Lowercase" => char::is_lowercase,
            "N" | "Nd" | "Number" => char::is_numeric,
            "Z" | "Zs" | "White_Space" => char::is_whitespace,
            "Cc" => char::is_control,
            _ => return None,
        };
        Some(Item::Class(test, wanted))
    }

    fn set(&mut self) -> Option<Set> {
        let is_negated = self.eat("^");
        let mut items = vec![];
        loop {
            let c = self.peek()?;
            self.at += 1;
            let first = match c {
                // `[]` trong JavaScript không khớp với gì, còn ở nơi khác dấu này là một ký tự.
                ']' if !items.is_empty() || is_negated => break,
                '\\' if self.peek() == Some('b') => {
                    self.at += 1;
                    Item::Range('\u{8}', '\u{8}')
                }
                '\\' => self.escaped()?,
                '[' if self.peek() == Some(':') => return None,
                c => Item::Range(c, c),
            };
            let is_range =
                self.peek() == Some('-') && self.chars.get(self.at + 1).is_some_and(|c| *c != ']');
            if let (Item::Range(from, _), true) = (first, is_range) {
                self.at += 1;
                let to = match self.peek()? {
                    '\\' => {
                        self.at += 1;
                        self.escaped()?
                    }
                    c => {
                        self.at += 1;
                        Item::Range(c, c)
                    }
                };
                match to {
                    Item::Range(to, _) if from <= to => items.push(Item::Range(from, to)),
                    Item::Range(..) => return None,
                    class => items.extend([first, Item::Range('-', '-'), class]),
                }
            } else {
                items.push(first);
            }
        }
        Some(Set { items, is_negated })
    }
}

fn single(c: char) -> Re {
    Re::One(Set {
        items: vec![Item::Range(c, c)],
        is_negated: false,
    })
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
            assert!(matches(pattern, good), "{pattern} phải khớp {good}");
            assert!(!matches(pattern, bad), "{pattern} không được khớp {bad}");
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
