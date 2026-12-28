//! The Bru language: `name { … }` or `name [ … ]` blocks, opening and closing at the start of a line.

use crate::Unreadable;

#[derive(Debug, PartialEq)]
pub(super) struct Block {
    pub name: String,
    pub content: Content,
}

#[derive(Debug, PartialEq)]
pub(super) enum Content {
    /// The `key: value` lines.
    Entries(Vec<Entry>),
    /// Body, script, docs: verbatim, with the two leading spaces of indentation removed.
    Text(String),
    List(Vec<String>),
}

#[derive(Debug, PartialEq)]
pub(super) struct Entry {
    pub name: String,
    pub value: String,
    /// A line starting with `~` is disabled.
    pub enabled: bool,
    pub description: String,
}

const TEXT_BLOCKS: [&str; 10] = [
    "body",
    "body:json",
    "body:text",
    "body:xml",
    "body:sparql",
    "body:graphql",
    "body:graphql:vars",
    "script:pre-request",
    "script:post-response",
    "tests",
];

pub(super) fn parse(source: &str) -> Result<Vec<Block>, Unreadable> {
    let mut blocks = vec![];
    let mut lines = source.lines().enumerate();
    while let Some((number, line)) = lines.next() {
        if line.trim().is_empty() {
            continue;
        }
        let opened = line
            .trim_end()
            .strip_suffix('{')
            .map(|name| (name, "}"))
            .or_else(|| line.trim_end().strip_suffix('[').map(|name| (name, "]")));
        let Some((name, close)) = opened.filter(|_| !line.starts_with(char::is_whitespace)) else {
            return Err(broken(number, "this line is outside any block"));
        };
        let name = name.trim().to_owned();
        let mut inside = vec![];
        loop {
            let Some((_, line)) = lines.next() else {
                return Err(broken(number, "the block opened here is never closed"));
            };
            if line.trim_end() == close {
                break;
            }
            inside.push(line);
        }
        let content = if close == "]" {
            Content::List(list(&inside))
        } else if TEXT_BLOCKS.contains(&name.as_str()) || name == "docs" {
            Content::Text(text(&inside))
        } else {
            Content::Entries(entries(&inside))
        };
        blocks.push(Block { name, content });
    }
    Ok(blocks)
}

fn broken(number: usize, why: &str) -> Unreadable {
    Unreadable {
        message: format!("the .bru file is invalid: {why}"),
        at: Some((number + 1, 1)),
    }
}

fn text(lines: &[&str]) -> String {
    let plain: Vec<&str> = lines
        .iter()
        .map(|line| line.strip_prefix("  ").unwrap_or(line))
        .collect();
    plain.join("\n")
}

fn list(lines: &[&str]) -> Vec<String> {
    lines
        .iter()
        .flat_map(|line| line.split(','))
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_owned)
        .collect()
}

fn entries(lines: &[&str]) -> Vec<Entry> {
    let mut found: Vec<Entry> = vec![];
    let mut description = String::new();
    let mut lines = lines.iter();
    while let Some(line) = lines.next() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(note) = line.strip_prefix("@description(") {
            let note = note.strip_suffix(')').unwrap_or(note);
            note.trim_matches(['\'', '"']).clone_into(&mut description);
            continue;
        }
        let (enabled, line) = match line.strip_prefix('~') {
            Some(rest) => (false, rest),
            None => (true, line),
        };
        let (name, value) = split_entry(line);
        // A `@` before a variable name only marks a local variable.
        let name = name.strip_prefix('@').map_or(name.clone(), str::to_owned);
        let mut value = value.trim().to_owned();
        if value == "'''" {
            let mut long = vec![];
            for line in lines.by_ref() {
                if line.trim().starts_with("'''") {
                    break;
                }
                long.push(line.strip_prefix("    ").unwrap_or(line.trim_start()));
            }
            value = long.join("\n");
        }
        found.push(Entry {
            name,
            value,
            enabled,
            description: std::mem::take(&mut description),
        });
    }
    found
}

/// A key containing `:` is written in double quotes.
fn split_entry(line: &str) -> (String, &str) {
    if let Some(quoted) = line.strip_prefix('"') {
        let mut name = String::new();
        let mut letters = quoted.char_indices();
        while let Some((at, letter)) = letters.next() {
            match letter {
                '\\' => name.extend(letters.next().map(|(_, next)| next)),
                '"' => {
                    let rest = &quoted[at + 1..];
                    return (name, rest.strip_prefix(':').unwrap_or(rest));
                }
                letter => name.push(letter),
            }
        }
    }
    let (name, value) = line.split_once(':').unwrap_or((line, ""));
    (name.trim().to_owned(), value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_keys_and_text_are_read() {
        let found = parse(
            "meta {\n  name: Lấy 😀\n}\n\nheaders {\n  ~X-Off: 1\n  \"a:b\": c: d\n  @description('ghi chú')\n  X-Long: '''\n    một\n    hai\n  '''\n}\n\nbody:json {\n  {\n    \"a\": 1\n  }\n}\n\nvars:secret [\n  a,\n  b\n]\n",
        )
        .unwrap();
        let Content::Entries(headers) = &found[1].content else {
            panic!()
        };
        let rows: Vec<_> = headers
            .iter()
            .map(|one| (one.name.as_str(), one.value.as_str(), one.enabled))
            .collect();
        assert_eq!(
            rows,
            [
                ("X-Off", "1", false),
                ("a:b", "c: d", true),
                ("X-Long", "một\nhai", true)
            ]
        );
        assert_eq!(headers[2].description, "ghi chú");
        assert_eq!(found[2].content, Content::Text("{\n  \"a\": 1\n}".into()));
        assert_eq!(
            found[3].content,
            Content::List(vec!["a".into(), "b".into()])
        );
    }

    #[test]
    fn a_block_that_never_closes_says_where_it_opened() {
        assert_eq!(
            parse("meta {\n}\n\nget {\n url: x\n").unwrap_err().at,
            Some((4, 1))
        );
        assert_eq!(parse("lạc loài").unwrap_err().at, Some((1, 1)));
    }
}
