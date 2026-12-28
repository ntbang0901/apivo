//! Cut a `.http` file into requests: preamble, request line, headers, body, script.

/// A script written inline, or the path to the file holding it.
#[derive(Debug, PartialEq)]
pub(super) enum Code {
    Inline(String),
    File(String),
}

#[derive(Debug, Default)]
pub(super) struct Block {
    /// First line of the block, counted from 1.
    pub line: usize,
    /// Text after `###`.
    pub title: String,
    /// The `# @name value` lines.
    pub directives: Vec<(String, String)>,
    /// Empty when the block only declares variables.
    pub request_line: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<String>,
    pub before: Vec<Code>,
    pub after: Vec<Code>,
    /// The response is asked to be written to a file.
    pub saves_response: bool,
}

#[derive(Debug, Default)]
pub(super) struct File {
    /// `@name = value` variables, in effect for the whole file.
    pub variables: Vec<(String, String)>,
    pub blocks: Vec<Block>,
    /// The `import` and `run` lines of HTTP Client.
    pub skipped: Vec<String>,
}

#[derive(PartialEq)]
enum Part {
    Head,
    Url,
    Headers,
    Body,
}

pub(super) fn parse(text: &str) -> File {
    let mut file = File::default();
    let mut block = Block {
        line: 1,
        ..Block::default()
    };
    let mut part = Part::Head;
    let mut lines = text.lines().enumerate();
    while let Some((number, line)) = lines.next() {
        if let Some(title) = line.strip_prefix("###") {
            finish(&mut file, block);
            block = Block {
                line: number + 1,
                title: title.trim_start_matches('#').trim().to_owned(),
                ..Block::default()
            };
            part = Part::Head;
            continue;
        }
        let trimmed = line.trim();
        let script = match part {
            Part::Head | Part::Url => trimmed.strip_prefix("< "),
            Part::Headers | Part::Body => trimmed.strip_prefix("> "),
        };
        if let Some(start) = script
            && (part != Part::Url)
        {
            let code = code(start.trim(), &mut lines);
            match part {
                Part::Head => block.before.push(code),
                _ => block.after.push(code),
            }
            continue;
        }
        match part {
            Part::Head => {
                if let Some(comment) = comment(trimmed) {
                    directive(comment, &mut block);
                } else if let Some((name, value)) = variable(trimmed) {
                    file.variables.push((name, value));
                } else if is_reference(trimmed) {
                    file.skipped.push(trimmed.to_owned());
                } else if !trimmed.is_empty() {
                    block.request_line = trimmed.to_owned();
                    part = Part::Url;
                }
            }
            // A wrapped address continues on indented lines, or lines starting with `?` or `&`.
            Part::Url
                if !trimmed.is_empty()
                    && (line.starts_with(char::is_whitespace)
                        || trimmed.starts_with(['?', '&'])) =>
            {
                match comment(trimmed) {
                    Some(_) => {}
                    None => block.request_line = joined(&block.request_line, trimmed),
                }
            }
            Part::Url | Part::Headers => {
                if trimmed.is_empty() {
                    part = Part::Body;
                } else if comment(trimmed).is_none() {
                    part = Part::Headers;
                    let (name, value) = trimmed.split_once(':').unwrap_or((trimmed, ""));
                    block
                        .headers
                        .push((name.trim().to_owned(), value.trim().to_owned()));
                }
            }
            Part::Body => {
                if trimmed.starts_with(">>") {
                    block.saves_response = true;
                } else if !trimmed.starts_with("<> ") {
                    block.body.push(line.to_owned());
                }
            }
        }
    }
    finish(&mut file, block);
    file
}

/// `HTTP/1.1` at the end of the first line has to stay last when the address wraps.
fn joined(line: &str, more: &str) -> String {
    match line.rsplit_once(' ') {
        Some((start, version)) if version.starts_with("HTTP/") => {
            format!("{start}{more} {version}")
        }
        _ => format!("{line}{more}"),
    }
}

fn finish(file: &mut File, mut block: Block) {
    while block.body.last().is_some_and(|line| line.trim().is_empty()) {
        block.body.pop();
    }
    if !block.request_line.is_empty() {
        file.blocks.push(block);
    }
}

/// `import ./shared.http`, `run #login`, `run ./shared.http`.
fn is_reference(line: &str) -> bool {
    let target = ["import ", "run "]
        .iter()
        .find_map(|word| line.strip_prefix(word));
    target.is_some_and(|target| {
        let file = target.split(" (").next().unwrap_or(target).trim();
        file.starts_with('#') || file.ends_with(".http") || file.ends_with(".rest")
    })
}

fn comment(line: &str) -> Option<&str> {
    line.strip_prefix('#')
        .or_else(|| line.strip_prefix("//"))
        .map(str::trim)
}

fn directive(comment: &str, block: &mut Block) {
    let Some(rest) = comment.strip_prefix('@') else {
        return;
    };
    let (name, value) = rest
        .split_once(|c: char| c.is_whitespace() || c == '=')
        .unwrap_or((rest, ""));
    let value = value.trim().trim_start_matches('=').trim();
    block.directives.push((name.to_owned(), value.to_owned()));
}

fn variable(line: &str) -> Option<(String, String)> {
    let (name, value) = line.strip_prefix('@')?.split_once('=')?;
    let name = name.trim();
    let is_name = !name.is_empty() && !name.contains(char::is_whitespace);
    is_name.then(|| (name.to_owned(), value.trim().to_owned()))
}

/// `{% … %}` may span lines, otherwise it is a file path.
fn code<'a>(start: &str, lines: &mut impl Iterator<Item = (usize, &'a str)>) -> Code {
    let Some(first) = start.strip_prefix("{%") else {
        return Code::File(start.to_owned());
    };
    let mut found = vec![];
    let mut line = first;
    loop {
        if let Some((last, _)) = line.split_once("%}") {
            found.push(last);
            break;
        }
        found.push(line);
        match lines.next() {
            Some((_, next)) => line = next,
            None => break,
        }
    }
    let indent = found
        .iter()
        .skip(1)
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.len() - line.trim_start().len())
        .min()
        .unwrap_or(0);
    let plain: Vec<&str> = found
        .iter()
        .enumerate()
        .map(|(index, line)| match index {
            0 => line.trim(),
            _ => line.get(indent..).unwrap_or(line.trim_start()),
        })
        .collect();
    Code::Inline(plain.join("\n").trim().to_owned())
}
