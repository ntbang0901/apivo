use std::ops::Range;

use super::{Argument, Call, Expression, Function, Question, Resend, ResponseRef, Source};

pub(super) fn expression(text: &str) -> Option<Result<Expression, String>> {
    if let Some(rest) = text.trim_start().strip_prefix('?') {
        return question(rest).map(Ok);
    }
    let parts = split(text, '|');
    let (first, functions) = parts.split_first()?;
    let source = match source(first.trim()) {
        Some(Ok(source)) => source,
        Some(Err(reason)) => return Some(Err(reason)),
        // With no function and no special source, it is an ordinary variable name.
        None if functions.is_empty() || first.trim().is_empty() => return None,
        None => Source::Variable(first.trim().to_owned()),
    };
    // A variable name with `|` followed by any text is the author's naming, not a wrong function call.
    if !functions.iter().all(|part| looks_like_call(part)) {
        return None;
    }
    let calls = functions.iter().map(|part| call(part)).collect();
    Some(Result::map(calls, |calls| Expression { source, calls }))
}

/// Where every variable `name` sits in an expression already known to be valid.
pub(super) fn names(text: &str, name: &str) -> Vec<Range<usize>> {
    let place = |part: &str| {
        let part = part.trim();
        let start = part.as_ptr() as usize - text.as_ptr() as usize;
        start..start + part.len()
    };
    let parts = split(text, '|');
    let mut found = vec![];
    if parts[0].trim() == name {
        found.push(place(parts[0]));
    }
    for part in &parts[1..] {
        let inside = part.trim().strip_suffix(')').and_then(|call| {
            let (_, args) = call.split_once('(')?;
            Some(args)
        });
        let args = inside.map(|args| split(args, ',')).unwrap_or_default();
        found.extend(args.into_iter().filter(|arg| arg.trim() == name).map(place));
    }
    found
}

/// Choices and functions share the `|`. Only trailing parts that name a real function, after a space, are
/// functions: `{{?Depot|HN|SG}}` is three parts, `{{?Password | sha256}}` is a prompt then a hash.
fn question(text: &str) -> Option<Expression> {
    let mut rest = text;
    let mut calls = vec![];
    while let Some(at) = last_pipe(rest) {
        if !rest[..at].ends_with(' ') {
            break;
        }
        let Ok(found) = call(&rest[at + 1..]) else {
            break;
        };
        calls.insert(0, found);
        rest = &rest[..at];
    }
    Some(Expression {
        source: Source::Question(Question::parse(rest)?),
        calls,
    })
}

fn last_pipe(text: &str) -> Option<usize> {
    let parts = split(text, '|');
    (parts.len() > 1).then(|| text.len() - parts[parts.len() - 1].len() - 1)
}

fn source(text: &str) -> Option<Result<Source, String>> {
    let make = |kind: &str| {
        let rest = text.strip_prefix(kind)?.trim_start();
        rest.starts_with('(').then(|| arguments(rest))
    };
    if let Some(args) = make("$file") {
        return Some(args.and_then(|args| match &args[..] {
            [Argument::Text(path)] if !path.trim().is_empty() => Ok(Source::File(path.clone())),
            _ => Err("write the path in quotes: $file('./file-name')".to_owned()),
        }));
    }
    make("$response").map(|args| args.and_then(|args| response(&args)))
}

fn response(args: &[Argument]) -> Result<Source, String> {
    const USAGE: &str = "write it as $response('Request name', '$.token')";
    let mut texts = vec![];
    for arg in args {
        match arg {
            Argument::Text(text) => texts.push(text.trim()),
            Argument::Variable(_) => return Err(USAGE.to_owned()),
        }
    }
    let (request, path, when) = match texts[..] {
        [request] => (request, "", ""),
        [request, path] => (request, path, ""),
        [request, path, when] => (request, path, when),
        _ => return Err(USAGE.to_owned()),
    };
    if request.is_empty() {
        return Err(USAGE.to_owned());
    }
    Ok(Source::Response(ResponseRef {
        request: request.to_owned(),
        path: path.to_owned(),
        resend: resend(when).ok_or_else(|| {
            format!("unknown option \"{when}\"; use auto, always, or a duration such as 15m")
        })?,
    }))
}

fn resend(text: &str) -> Option<Resend> {
    match text {
        "" => return Some(Resend::Never),
        "auto" => return Some(Resend::Missing),
        "always" => return Some(Resend::Always),
        _ => {}
    }
    let unit = match text.chars().last()? {
        's' => 1,
        'm' => 60,
        'h' => 3600,
        'd' => 86400,
        _ => return None,
    };
    let count: u64 = text[..text.len() - 1].trim().parse().ok()?;
    count.checked_mul(unit).map(Resend::Older)
}

/// The form `name` or `name(…)`, whether or not a function of that name exists.
fn looks_like_call(text: &str) -> bool {
    let text = text.trim();
    let name = text.split('(').next().unwrap_or_default().trim_end();
    let has_parens = text.contains('(');
    !name.is_empty()
        && name.chars().all(|letter| letter.is_ascii_alphanumeric())
        && (!has_parens || text.ends_with(')'))
}

fn call(text: &str) -> Result<Call, String> {
    let text = text.trim();
    let (name, args) = match text.find('(') {
        Some(at) => (text[..at].trim_end(), arguments(&text[at..])?),
        None => (text, vec![]),
    };
    let function =
        Function::named(name).ok_or_else(|| format!("there is no function named {name}"))?;
    if !function.takes(args.len()) {
        return Err(match function.args {
            "" => format!("the function {name} takes nothing in parentheses"),
            args => format!("write the function {name} as {name}({args})"),
        });
    }
    Ok(Call { function, args })
}

/// Reads `('text', "text", variable name)`.
fn arguments(text: &str) -> Result<Vec<Argument>, String> {
    let inside = text
        .strip_prefix('(')
        .and_then(|text| text.strip_suffix(')'))
        .ok_or("missing closing parenthesis")?;
    if inside.trim().is_empty() {
        return Ok(vec![]);
    }
    split(inside, ',').into_iter().map(argument).collect()
}

fn argument(text: &str) -> Result<Argument, String> {
    let text = text.trim();
    let Some(quote @ ('\'' | '"')) = text.chars().next() else {
        return match text {
            "" => Err("there is an extra comma in the parentheses".to_owned()),
            name => Ok(Argument::Variable(name.to_owned())),
        };
    };
    let mut value = String::new();
    let mut letters = text[1..].chars();
    while let Some(letter) = letters.next() {
        if letter == quote {
            return match letters.as_str() {
                "" => Ok(Argument::Text(value)),
                more => Err(format!("unexpected text after the closing quote: {more}")),
            };
        }
        match (letter, letters.clone().next()) {
            ('\\', Some(next)) if next == quote || next == '\\' => {
                value.push(next);
                letters.next();
            }
            _ => value.push(letter),
        }
    }
    Err("missing closing quote".to_owned())
}

/// Splits at every `separator` outside quotes and parentheses. Quotes only mean something inside parentheses,
/// because variable names and prompts may contain them: `{{?Today's code}}`.
fn split(text: &str, separator: char) -> Vec<&str> {
    let mut parts = vec![];
    let mut start = 0;
    let mut depth = 0_u32;
    let mut quote = None;
    let mut escaped = false;
    // The inside of a pair of parentheses starts out already in parentheses.
    let quotes_everywhere = separator == ',';
    for (at, letter) in text.char_indices() {
        if let Some(open) = quote {
            match letter {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                _ if letter == open => quote = None,
                _ => {}
            }
            continue;
        }
        match letter {
            '\'' | '"' if depth > 0 || quotes_everywhere => quote = Some(letter),
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ if letter == separator && depth == 0 => {
                parts.push(&text[start..at]);
                start = at + letter.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    parts
}
