//! Giữ chú thích người dùng tự viết trong file YAML khi app ghi lại file đó.

use std::collections::HashSet;

use super::disk;

/// Một nấc trên đường tới một dòng: khóa của object, hoặc một mục của danh sách.
enum Step<'a> {
    Key(&'a str),
    Item(usize),
}

/// Mục của danh sách nhận ra bằng `id`, rồi `name`, rồi chỗ đứng.
#[derive(Default)]
struct Item<'a> {
    id: Option<&'a str>,
    name: Option<&'a str>,
    at: usize,
}

struct Line<'a> {
    text: &'a str,
    /// Trống với dòng trống, dòng chú thích và ruột của chữ nhiều dòng.
    path: Vec<Step<'a>>,
    /// Dòng này mở một mục danh sách: số nấc tính tới mục đó.
    opens: Option<usize>,
    comment: Option<&'a str>,
}

struct Scan<'a> {
    lines: Vec<Line<'a>>,
    items: Vec<Item<'a>>,
}

/// `new` kèm mọi chú thích của `old`. Chú thích đi theo dòng đứng ngay sau nó; dòng đó không còn thì
/// theo phần tử chứa nó, không còn nữa thì xuống cuối file. Chú thích `new` đã có thì không chép nữa,
/// nên gọi lần lượt với bản của hai bên được.
pub(crate) fn carry(old: &str, new: &str) -> String {
    if !old.contains('#') {
        return new.to_owned();
    }
    let (mut from, to) = (scan(old), scan(new));
    let known: HashSet<&str> = to.lines.iter().filter_map(|line| line.comment).collect();
    for line in &mut from.lines {
        line.comment = line.comment.filter(|note| !known.contains(note));
    }
    let mut before: Vec<Vec<&str>> = to.lines.iter().map(|_| vec![]).collect();
    let mut beside: Vec<Option<&str>> = vec![None; to.lines.len()];
    let (mut head, mut tail, mut waiting) = (vec![], vec![], vec![]);
    let mut started = false;
    for line in &from.lines {
        if line.path.is_empty() {
            waiting.extend(line.comment);
            continue;
        }
        if !started {
            head.append(&mut waiting);
            started = true;
        }
        let place = |path: &[Step]| {
            to.lines.iter().position(|other| {
                other.path.len() >= path.len() && same(&from, path, &to, &other.path)
            })
        };
        // Khóa bị bỏ vì mang giá trị mặc định thì chú thích lên phần tử chứa nó. Cả mục bị bớt thì
        // không gán nhầm cho thứ khác.
        let above = |path: &[Step]| {
            let mut depth = path.len();
            while depth > 0 {
                if let Some(at) = place(&path[..depth]) {
                    return Some(at);
                }
                if matches!(path[depth - 1], Step::Item(_)) {
                    break;
                }
                depth -= 1;
            }
            None
        };
        if !waiting.is_empty() {
            match above(&line.path[..line.opens.unwrap_or(line.path.len())]) {
                Some(at) => before[at].append(&mut waiting),
                None => tail.append(&mut waiting),
            }
        }
        let Some(comment) = line.comment else {
            continue;
        };
        match place(&line.path) {
            Some(at)
                if to.lines[at].path.len() == line.path.len()
                    && to.lines[at].comment.is_none()
                    && beside[at].is_none() =>
            {
                beside[at] = Some(comment);
            }
            _ => match above(&line.path) {
                Some(at) => before[at].push(comment),
                None => tail.push(comment),
            },
        }
    }
    tail.append(&mut waiting);

    let mut out: Vec<String> = head.into_iter().map(str::to_owned).collect();
    for ((line, notes), note) in to.lines.iter().zip(before).zip(beside) {
        let indent = &line.text[..line.text.len() - line.text.trim_start().len()];
        out.extend(notes.into_iter().map(|note| format!("{indent}{note}")));
        out.push(match note {
            Some(note) => format!("{} {note}", line.text),
            None => line.text.to_owned(),
        });
    }
    out.extend(tail.into_iter().map(str::to_owned));
    out.push(String::new());
    let merged = out.join("\n");
    // Chú thích không được phép đổi nghĩa file. Đọc ra khác đi thì thà mất chú thích.
    let value = |text: &str| disk::parse::<serde_json::Value>(text).ok();
    if value(&merged) == value(new) {
        merged
    } else {
        new.to_owned()
    }
}

fn same(from: &Scan, a: &[Step], to: &Scan, b: &[Step]) -> bool {
    a.iter().zip(b).all(|pair| match pair {
        (Step::Key(a), Step::Key(b)) => a == b,
        (Step::Item(a), Step::Item(b)) => {
            let (a, b) = (&from.items[*a], &to.items[*b]);
            match (a.id.zip(b.id), a.name.zip(b.name)) {
                (Some((a, b)), _) => a == b,
                (None, Some((a, b))) => a == b,
                (None, None) => a.at == b.at,
            }
        }
        _ => false,
    })
}

/// Đủ cho YAML dạng khối, là dạng app ghi ra và người dùng thường viết tay.
fn scan(text: &str) -> Scan<'_> {
    let mut scan = Scan {
        lines: vec![],
        items: vec![],
    };
    // Những nấc đang mở, mỗi nấc kèm cột của nó.
    let mut open: Vec<(usize, Step)> = vec![];
    let mut block: Option<usize> = None;
    for line in text.lines() {
        let mut rest = line.trim_start_matches(' ');
        let mut column = line.len() - rest.len();
        let inside = block.is_some_and(|key| rest.is_empty() || column > key);
        if inside || rest.is_empty() || rest.starts_with('#') {
            scan.lines.push(Line {
                text: line,
                path: vec![],
                opens: None,
                comment: (!inside && !rest.is_empty()).then_some(rest),
            });
            continue;
        }
        block = None;
        let mut opens = None;
        while rest == "-" || rest.starts_with("- ") {
            let mut at = 0;
            while let Some((depth, step)) = open.last() {
                match step {
                    Step::Item(item) if *depth == column => at = scan.items[*item].at + 1,
                    _ if *depth <= column => break,
                    _ => {}
                }
                open.pop();
            }
            scan.items.push(Item {
                at,
                ..Item::default()
            });
            open.push((column, Step::Item(scan.items.len() - 1)));
            opens = opens.or(Some(open.len()));
            let value = rest[1..].trim_start();
            column += rest.len() - value.len();
            rest = value;
        }
        let (key, value) = match rest.split_once(": ") {
            Some((key, value)) => (Some(key), value.trim_start()),
            None => match rest.strip_suffix(':') {
                Some(key) => (Some(key), ""),
                None => (None, rest),
            },
        };
        let comment = comment_after(value);
        let value = value[..value.len() - comment.map_or(0, str::len)].trim_end();
        if let Some(key) = key {
            while open.last().is_some_and(|(depth, _)| *depth >= column) {
                open.pop();
            }
            if let Some((_, Step::Item(item))) = open.last() {
                let item = &mut scan.items[*item];
                match key {
                    "id" => item.id = Some(unquoted(value)),
                    "name" => item.name = Some(unquoted(value)),
                    _ => {}
                }
            }
            open.push((column, Step::Key(key)));
        }
        if value.starts_with(['|', '>']) {
            block = Some(open.last().map_or(0, |(depth, _)| *depth));
        }
        scan.lines.push(Line {
            text: line,
            path: open
                .iter()
                .map(|(_, step)| match step {
                    Step::Key(key) => Step::Key(key),
                    Step::Item(item) => Step::Item(*item),
                })
                .collect(),
            opens,
            comment,
        });
    }
    scan
}

/// Chú thích đứng sau một giá trị. `#` nằm trong nháy hay dính liền chữ thì không phải.
fn comment_after(value: &str) -> Option<&str> {
    let start = match value.chars().next() {
        Some(quote @ ('"' | '\'')) => after_quoted(value, quote),
        _ => 0,
    };
    if start == 0 && value.starts_with('#') {
        return Some(value);
    }
    let at = value[start..].find(" #")?;
    Some(&value[start + at + 1..])
}

/// Chỗ ngay sau dấu nháy đóng của chữ đứng đầu `value`.
fn after_quoted(value: &str, quote: char) -> usize {
    let mut chars = value.char_indices().skip(1).peekable();
    while let Some((at, c)) = chars.next() {
        let escaped = quote == '"' && c == '\\'
            || quote == '\'' && c == quote && chars.peek().is_some_and(|(_, next)| *next == quote);
        if escaped {
            chars.next();
        } else if c == quote {
            return at + 1;
        }
    }
    value.len()
}

fn unquoted(value: &str) -> &str {
    value.trim_matches(['"', '\''])
}
