//! Keeps the comments the user wrote in a YAML file when the app writes that file again.

use std::collections::HashSet;

use super::disk;

/// One step on the path to a line: a key of an object, or an entry of a list.
enum Step<'a> {
    Key(&'a str),
    Item(usize),
}

/// A list entry is recognized by `id`, then `name`, then position.
#[derive(Default)]
struct Item<'a> {
    id: Option<&'a str>,
    name: Option<&'a str>,
    at: usize,
}

struct Line<'a> {
    text: &'a str,
    /// Empty for blank lines, comment lines and the inside of multi-line text.
    path: Vec<Step<'a>>,
    /// This line opens a list entry: the number of steps up to that entry.
    opens: Option<usize>,
    comment: Option<&'a str>,
}

struct Scan<'a> {
    lines: Vec<Line<'a>>,
    items: Vec<Item<'a>>,
}

/// `new` together with every comment of `old`. A comment travels with the line right after it; if
/// that line is gone it follows the containing item, and if that is gone too it goes to the end of
/// the file. Comments `new` already has are not copied again, so it can be applied to both sides'
/// versions in turn.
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
        // A key dropped for holding the default value moves its comment to the containing item. A
        // whole removed entry is not attached to something else by mistake.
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
    // Comments must not change the meaning of the file. If it would read differently, losing the
    // comments is better.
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

/// Enough for block-style YAML, which is what the app writes and users usually type.
fn scan(text: &str) -> Scan<'_> {
    let mut scan = Scan {
        lines: vec![],
        items: vec![],
    };
    // The open levels, each with its column.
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

/// A comment after a value. A `#` inside quotes or stuck to text is not one.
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

/// The position right after the closing quote of the string at the start of `value`.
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
