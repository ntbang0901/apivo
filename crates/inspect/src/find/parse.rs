//! Reads regular expressions written the JavaScript way, which users know from scripts.

use super::PatternError;

/// Parentheses nested deeper than this can only be a pattern generated to hang the app.
const DEEPEST: usize = 100;
const MOST_REPEATS: u32 = 1000;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Node {
    Char(char),
    Any,
    Set(Set),
    Start,
    End,
    /// `\b` when `true`, `\B` when `false`.
    Edge(bool),
    Group(Option<usize>, Box<Node>),
    All(Vec<Node>),
    Either(Vec<Node>),
    Repeat {
        node: Box<Node>,
        min: u32,
        max: Option<u32>,
        greedy: bool,
    },
    Ahead {
        wanted: bool,
        node: Box<Node>,
    },
    Same(usize),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Set {
    pub negated: bool,
    pub items: Vec<Item>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Item {
    Range(char, char),
    Digit(bool),
    Word(bool),
    Space(bool),
}

pub(super) struct Parser {
    chars: Vec<char>,
    at: usize,
    depth: usize,
    /// The name of each group, in the order of the opening parentheses.
    pub names: Vec<Option<String>>,
}

type Parsed<T> = Result<T, PatternError>;

impl Parser {
    pub fn new(text: &str) -> Self {
        Self {
            chars: text.chars().collect(),
            at: 0,
            depth: 0,
            names: vec![],
        }
    }

    pub fn parse(&mut self) -> Parsed<Node> {
        let node = self.either()?;
        if self.peek().is_some() {
            return self.fail(self.at, "unmatched )");
        }
        Ok(node)
    }

    fn fail<T>(&self, at: usize, message: impl Into<String>) -> Parsed<T> {
        Err(PatternError {
            message: message.into(),
            at,
        })
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn eat(&mut self, wanted: &str) -> bool {
        let mut rest = self.chars[self.at..].iter();
        let same = wanted.chars().all(|c| rest.next() == Some(&c));
        if same {
            self.at += wanted.chars().count();
        }
        same
    }

    fn either(&mut self) -> Parsed<Node> {
        let mut ways = vec![self.all()?];
        while self.eat("|") {
            ways.push(self.all()?);
        }
        Ok(if ways.len() == 1 {
            ways.remove(0)
        } else {
            Node::Either(ways)
        })
    }

    fn all(&mut self) -> Parsed<Node> {
        let mut nodes = vec![];
        while let Some(c) = self.peek()
            && c != '|'
            && c != ')'
        {
            let start = self.at;
            let node = self.one()?;
            nodes.push(self.repeated(node, start)?);
        }
        Ok(Node::All(nodes))
    }

    fn repeated(&mut self, node: Node, start: usize) -> Parsed<Node> {
        let Some((min, max)) = self.times()? else {
            return Ok(node);
        };
        if matches!(
            node,
            Node::Start | Node::End | Node::Edge(_) | Node::Ahead { .. }
        ) {
            return self.fail(start, "this cannot be repeated");
        }
        let greedy = !self.eat("?");
        let again = self.at;
        if self.times()?.is_some() {
            return self.fail(again, "unexpected quantifier");
        }
        Ok(Node::Repeat {
            node: Box::new(node),
            min,
            max,
            greedy,
        })
    }

    fn times(&mut self) -> Parsed<Option<(u32, Option<u32>)>> {
        Ok(match self.peek() {
            Some('*') => self.step((0, None)),
            Some('+') => self.step((1, None)),
            Some('?') => self.step((0, Some(1))),
            Some('{') => return self.count(),
            _ => None,
        })
    }

    fn step<T>(&mut self, value: T) -> Option<T> {
        self.at += 1;
        Some(value)
    }

    /// `{2}`, `{2,}`, `{2,5}`. Braces written any other way are literal, so searching for
    /// `{{baseUrl}}` needs no escaping.
    fn count(&mut self) -> Parsed<Option<(u32, Option<u32>)>> {
        let start = self.at;
        self.at += 1;
        let min = self.number();
        let max = if self.eat(",") {
            self.number().map_or(Some(None), |max| Some(Some(max)))
        } else {
            min.map(Some)
        };
        let (Some(min), Some(max), true) = (min, max, self.eat("}")) else {
            self.at = start;
            return Ok(None);
        };
        if max.is_some_and(|max| max < min) {
            return self.fail(start, "the minimum repeat count is larger than the maximum");
        }
        if min.max(max.unwrap_or(0)) > MOST_REPEATS {
            return self.fail(
                start,
                format!("at most {MOST_REPEATS} repetitions are allowed"),
            );
        }
        Ok(Some((min, max)))
    }

    fn number(&mut self) -> Option<u32> {
        let mut number = None;
        while let Some(digit) = self.peek().and_then(|c| c.to_digit(10)) {
            number = Some(
                number
                    .unwrap_or(0_u32)
                    .saturating_mul(10)
                    .saturating_add(digit),
            );
            self.at += 1;
        }
        number
    }

    fn one(&mut self) -> Parsed<Node> {
        let start = self.at;
        let Some(c) = self.peek() else {
            return Ok(Node::All(vec![]));
        };
        if c == '{' && self.count()?.is_some() {
            return self.fail(start, "there is nothing to repeat before {");
        }
        self.at += 1;
        Ok(match c {
            '.' => Node::Any,
            '^' => Node::Start,
            '$' => Node::End,
            '*' | '+' | '?' => {
                return self.fail(start, format!("there is nothing to repeat before {c}"));
            }
            '(' => self.group(start)?,
            '[' => Node::Set(self.set(start)?),
            '\\' => self.escape(start)?,
            c => Node::Char(c),
        })
    }

    fn group(&mut self, start: usize) -> Parsed<Node> {
        if self.depth == DEEPEST {
            return self.fail(start, "groups are nested too deeply");
        }
        self.depth += 1;
        let mut wanted = None;
        let mut index = None;
        if self.eat("?=") {
            wanted = Some(true);
        } else if self.eat("?!") {
            wanted = Some(false);
        } else if self.eat("?<=") || self.eat("?<!") {
            return self.fail(start, "(?<= and (?<! are not supported");
        } else if !self.eat("?:") {
            let name = if self.eat("?<") || self.eat("?P<") {
                Some(self.name(start)?)
            } else if self.peek() == Some('?') {
                return self.fail(start, "this kind of group is not supported");
            } else {
                None
            };
            self.names.push(name);
            index = Some(self.names.len());
        }
        let node = Box::new(self.either()?);
        if !self.eat(")") {
            return self.fail(start, "this ( is never closed");
        }
        self.depth -= 1;
        Ok(match wanted {
            Some(wanted) => Node::Ahead { wanted, node },
            None => Node::Group(index, node),
        })
    }

    fn name(&mut self, start: usize) -> Parsed<String> {
        let rest = &self.chars[self.at..];
        let length = rest.iter().position(|c| *c == '>').unwrap_or(0);
        let name: String = rest[..length].iter().collect();
        let is_plain = name.chars().all(|c| c.is_alphanumeric() || c == '_');
        if name.is_empty() || !is_plain {
            return self.fail(
                start,
                "a group name may only contain letters, digits and underscores",
            );
        }
        if self.names.iter().flatten().any(|known| *known == name) {
            return self.fail(start, format!("there is already a group named {name}"));
        }
        self.at += length + 1;
        Ok(name)
    }

    fn escape(&mut self, start: usize) -> Parsed<Node> {
        let set = |item| {
            Node::Set(Set {
                negated: false,
                items: vec![item],
            })
        };
        if let Some(item) = self.shorthand() {
            return Ok(set(item));
        }
        match self.peek() {
            Some('b') => Ok(self.keep(Node::Edge(true))),
            Some('B') => Ok(self.keep(Node::Edge(false))),
            Some(c @ '1'..='9') => {
                let group = self.number().unwrap_or(0) as usize;
                if group > self.names.len() {
                    return self.fail(start, format!("there is no group {group} before \\{c}"));
                }
                Ok(Node::Same(group))
            }
            _ => Ok(Node::Char(self.literal(start)?)),
        }
    }

    fn keep(&mut self, node: Node) -> Node {
        self.at += 1;
        node
    }

    fn shorthand(&mut self) -> Option<Item> {
        let item = match self.peek()? {
            'd' => Item::Digit(true),
            'D' => Item::Digit(false),
            'w' => Item::Word(true),
            'W' => Item::Word(false),
            's' => Item::Space(true),
            'S' => Item::Space(false),
            _ => return None,
        };
        self.step(item)
    }

    /// A character written after `\`.
    fn literal(&mut self, start: usize) -> Parsed<char> {
        let Some(c) = self.peek() else {
            return self.fail(start, "a character must follow \\");
        };
        self.at += 1;
        Ok(match c {
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'f' => '\u{c}',
            'v' => '\u{b}',
            '0' => '\0',
            'x' => self.code(start, 2)?,
            'u' => self.code(start, 4)?,
            c if c.is_ascii_alphabetic() => {
                return self.fail(start, format!("\\{c} is not supported"));
            }
            c => c,
        })
    }

    fn code(&mut self, start: usize, digits: usize) -> Parsed<char> {
        let end = self.at + digits;
        let text: String = self.chars.get(self.at..end).unwrap_or(&[]).iter().collect();
        let code = u32::from_str_radix(&text, 16).ok().and_then(char::from_u32);
        match code {
            Some(c) => {
                self.at = end;
                Ok(c)
            }
            None => self.fail(
                start,
                format!("exactly {digits} hex digits are expected here"),
            ),
        }
    }

    fn set(&mut self, start: usize) -> Parsed<Set> {
        let mut set = Set {
            negated: self.eat("^"),
            items: vec![],
        };
        loop {
            if self.eat("]") {
                return Ok(set);
            }
            let from = self.at;
            let Some(item) = self.set_item()? else {
                return self.fail(start, "this [ is never closed");
            };
            let is_range = self.peek() == Some('-')
                && !matches!(self.chars.get(self.at + 1), None | Some(']'));
            let (Item::Range(low, _), true) = (item, is_range) else {
                set.items.push(item);
                continue;
            };
            self.at += 1;
            match self.set_item()? {
                Some(Item::Range(high, _)) if low <= high => {
                    set.items.push(Item::Range(low, high));
                }
                Some(Item::Range(..)) => {
                    return self.fail(from, "this character range is reversed");
                }
                Some(other) => {
                    set.items.extend([item, Item::Range('-', '-'), other]);
                }
                None => return self.fail(start, "this [ is never closed"),
            }
        }
    }

    fn set_item(&mut self) -> Parsed<Option<Item>> {
        let start = self.at;
        let Some(c) = self.peek() else {
            return Ok(None);
        };
        self.at += 1;
        if c != '\\' {
            return Ok(Some(Item::Range(c, c)));
        }
        if let Some(item) = self.shorthand() {
            return Ok(Some(item));
        }
        let c = if self.eat("b") {
            '\u{8}'
        } else {
            self.literal(start)?
        };
        Ok(Some(Item::Range(c, c)))
    }
}
