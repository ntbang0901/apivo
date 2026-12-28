//! Parse the text of a pattern into a tree.

use super::{Item, Re, Set, is_word};

pub(super) struct Parser {
    pub chars: Vec<char>,
    pub at: usize,
    pub depth: usize,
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

    pub fn any(&mut self) -> Option<Re> {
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
                    // A `{` not followed by a count is a literal.
                    None => {
                        self.at = start;
                        return Some(one);
                    }
                }
            }
            _ => return Some(one),
        };
        self.at += 1;
        // Lazy or greedy only changes the order of attempts.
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
            // Back-reference to a matched group.
            '1'..='9' => None,
            // Start and end of string in other languages.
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

    /// What follows `\`, valid both inside and outside brackets.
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
                // `[]` matches nothing in JavaScript, while elsewhere it is a literal.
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

fn is_digit(c: char) -> bool {
    c.is_ascii_digit()
}

fn is_line_end(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}
