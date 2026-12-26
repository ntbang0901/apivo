use std::fmt::Write;

/// Một bước đi xuống trong JSON.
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
    /// `..`: đi qua bao nhiêu bước cũng được.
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

/// Mọi đường dẫn bỏ qua trong body.
#[derive(Debug, Default)]
pub(super) struct Patterns {
    list: Vec<Vec<Part>>,
    pub unread: Vec<String>,
}

/// Đang khớp tới phần nào của những đường dẫn nào.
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

    /// Trạng thái sau một bước nữa, và chỗ vừa tới có bị bỏ qua không.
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

/// `None` khi dòng này trống hoặc không nói về body.
pub(super) fn read(text: &str) -> Result<Option<Vec<Part>>, String> {
    let text = text.trim();
    if text.is_empty() || text == super::answer::STATUS || super::answer::header_in(text).is_some()
    {
        return Ok(None);
    }
    let Some(mut rest) = text.strip_prefix('$') else {
        return Err("đường dẫn phải bắt đầu bằng $, ví dụ $.items[*].id".into());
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
            return Err(format!("không hiểu đường dẫn từ “{rest}”"));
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
        return Err("đường dẫn thiếu tên sau dấu chấm".into());
    }
    // Rộng hơn chuẩn: `$.x-id` không thể hiểu thành thứ gì khác.
    let is_plain = |char: char| is_word(char) || matches!(char, '-' | '$' | '@');
    if !name.chars().all(is_plain) {
        return Err(format!("tên “{name}” phải viết trong ngoặc: ['{name}']"));
    }
    parts.push(Part::Name(name.to_owned()));
    Ok(after)
}

fn bracket<'a>(rest: &'a str, parts: &mut Vec<Part>) -> Result<&'a str, String> {
    const UNCLOSED: &str = "đường dẫn thiếu dấu ]";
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
        return Err("đường dẫn thiếu dấu nháy đóng".into());
    }
    let (inside, after) = rest.split_once(']').ok_or(UNCLOSED)?;
    parts.push(match inside.trim() {
        "*" => Part::Any,
        index => Part::Index(index.parse().map_err(|_| {
            format!("trong ngoặc vuông chỉ dùng được *, số thứ tự hoặc 'tên', không dùng “{index}”")
        })?),
    });
    Ok(after)
}

fn is_word(char: char) -> bool {
    char.is_alphanumeric() || char == '_'
}

/// Đường dẫn đầy đủ, và đường dẫn chung cho mọi phần tử của các mảng trên đường đi.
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
