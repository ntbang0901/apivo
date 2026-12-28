use std::fmt::Write;

/// One step down into JSON.
#[derive(Clone, Copy, Debug)]
pub(super) enum Step<'a> {
    Name(&'a str),
    Index(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Part {
    Name(String),
    Index(usize),
    Any,
    /// `..`: any number of steps.
    Deep,
}

impl Part {
    fn accepts(&self, step: Step<'_>) -> bool {
        match (self, step) {
            (Self::Any, _) => true,
            (Self::Name(name), Step::Name(step)) => name == step,
            (Self::Index(index), Step::Index(step)) => *index == step,
            _ => false,
        }
    }
}

/// Every ignore path in the body.
#[derive(Debug, Default)]
pub(super) struct Patterns {
    list: Vec<Vec<Part>>,
    pub unread: Vec<String>,
}

/// How far into which paths the match has got.
pub(super) type State = Vec<(usize, usize)>;

impl Patterns {
    pub fn new(ignored: &[String]) -> Self {
        let mut patterns = Self::default();
        for text in ignored {
            match read(text) {
                Ok(Some(parts)) => patterns.list.push(parts),
                Ok(None) => {}
                Err(_) => patterns.unread.push(text.clone()),
            }
        }
        patterns
    }

    pub fn start(&self) -> State {
        (0..self.list.len()).map(|index| (index, 0)).collect()
    }

    pub fn is_whole(&self) -> bool {
        self.list.iter().any(Vec::is_empty)
    }

    /// The state after one more step, and whether the place reached is ignored.
    pub fn step(&self, state: &State, step: Step<'_>) -> (State, bool) {
        let mut next = State::new();
        let mut is_ignored = false;
        for &(pattern, mut at) in state {
            let parts = &self.list[pattern];
            if parts[at] == Part::Deep {
                next.push((pattern, at));
                at += 1;
            }
            if parts[at].accepts(step) {
                if at + 1 == parts.len() {
                    is_ignored = true;
                } else {
                    next.push((pattern, at + 1));
                }
            }
        }
        next.sort_unstable();
        next.dedup();
        (next, is_ignored)
    }
}

/// `None` when the line is empty or not about the body.
pub(super) fn read(text: &str) -> Result<Option<Vec<Part>>, String> {
    let text = text.trim();
    if text.is_empty() || text == super::answer::STATUS || super::answer::header_in(text).is_some()
    {
        return Ok(None);
    }
    let Some(mut rest) = text.strip_prefix('$') else {
        return Err("a path must start with $, for example $.items[*].id".into());
    };
    let mut parts = vec![];
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("..") {
            parts.push(Part::Deep);
            rest = after;
            if !rest.starts_with('[') {
                rest = name(rest, &mut parts)?;
                continue;
            }
        } else if let Some(after) = rest.strip_prefix('.') {
            rest = name(after, &mut parts)?;
            continue;
        }
        let Some(after) = rest.strip_prefix('[') else {
            return Err(format!("could not understand the path from “{rest}”"));
        };
        rest = bracket(after, &mut parts)?;
    }
    Ok(Some(parts))
}

fn name<'a>(rest: &'a str, parts: &mut Vec<Part>) -> Result<&'a str, String> {
    if let Some(after) = rest.strip_prefix('*') {
        parts.push(Part::Any);
        return Ok(after);
    }
    let end = rest.find(['.', '[']).unwrap_or(rest.len());
    let (name, after) = rest.split_at(end);
    if name.is_empty() {
        return Err("the path has no name after a dot".into());
    }
    // Looser than the standard: `$.x-id` cannot mean anything else.
    let is_plain = |char: char| is_word(char) || matches!(char, '-' | '$' | '@');
    if !name.chars().all(is_plain) {
        return Err(format!(
            "the name “{name}” must be written in brackets: ['{name}']"
        ));
    }
    parts.push(Part::Name(name.to_owned()));
    Ok(after)
}

fn bracket<'a>(rest: &'a str, parts: &mut Vec<Part>) -> Result<&'a str, String> {
    const UNCLOSED: &str = "the path is missing a ]";
    let rest = rest.trim_start();
    if let Some(quote) = rest
        .chars()
        .next()
        .filter(|first| matches!(first, '\'' | '"'))
    {
        let mut name = String::new();
        let mut chars = rest[1..].char_indices();
        while let Some((at, char)) = chars.next() {
            if char == quote {
                parts.push(Part::Name(name));
                let after = rest[at + 2..].trim_start();
                return after.strip_prefix(']').ok_or(UNCLOSED.into());
            }
            if char == '\\' {
                name.extend(chars.next().map(|(_, escaped)| match escaped {
                    'n' => '\n',
                    't' => '\t',
                    'r' => '\r',
                    other => other,
                }));
            } else {
                name.push(char);
            }
        }
        return Err("the path is missing a closing quote".into());
    }
    let (inside, after) = rest.split_once(']').ok_or(UNCLOSED)?;
    parts.push(match inside.trim() {
        "*" => Part::Any,
        index => {
            Part::Index(index.parse().map_err(|_| {
                format!("brackets only take *, an index or a 'name', not “{index}”")
            })?)
        }
    });
    Ok(after)
}

fn is_word(char: char) -> bool {
    char.is_alphanumeric() || char == '_'
}

/// The full path, and the path that covers every element of the arrays along the way.
pub(super) fn write(steps: &[Step<'_>]) -> (String, String) {
    let (mut exact, mut general) = (String::from("$"), String::from("$"));
    for step in steps {
        match step {
            Step::Index(index) => {
                let _ = write!(exact, "[{index}]");
                general.push_str("[*]");
            }
            Step::Name(name) => {
                let starts_well = name.chars().next().is_some_and(|first| !first.is_numeric());
                let is_plain = starts_well && name.chars().all(is_word);
                let part = if is_plain {
                    format!(".{name}")
                } else {
                    let name = name
                        .replace('\\', r"\\")
                        .replace('\'', r"\'")
                        .replace('\n', r"\n")
                        .replace('\r', r"\r")
                        .replace('\t', r"\t");
                    format!("['{name}']")
                };
                exact.push_str(&part);
                general.push_str(&part);
            }
        }
    }
    (exact, general)
}
