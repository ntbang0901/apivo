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
        // Không có hàm nào và cũng không phải nguồn đặc biệt thì là tên biến như của Postman.
        None if functions.is_empty() || first.trim().is_empty() => return None,
        None => Source::Variable(first.trim().to_owned()),
    };
    // Tên biến có dấu `|` rồi tới chữ bất kỳ là chuyện của người đặt tên, không phải gọi hàm sai.
    if !functions.iter().all(|part| looks_like_call(part)) {
        return None;
    }
    let calls = functions.iter().map(|part| call(part)).collect();
    Some(Result::map(calls, |calls| Expression { source, calls }))
}

/// Chỗ đứng của mọi tên biến `name` trong một biểu thức đã biết là đúng.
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

/// Lựa chọn và hàm cùng dùng dấu `|`. Chỉ những đoạn cuối trùng tên một hàm có thật, đứng sau dấu
/// cách, mới là hàm: `{{?Kho|HN|SG}}` là ba phần, `{{?Mật khẩu | sha256}}` là câu hỏi rồi băm.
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
            _ => Err("viết đường dẫn trong dấu nháy: $file('./ten-file')".to_owned()),
        }));
    }
    make("$response").map(|args| args.and_then(|args| response(&args)))
}

fn response(args: &[Argument]) -> Result<Source, String> {
    const USAGE: &str = "viết theo mẫu $response('Tên request', '$.token')";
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
            format!("không hiểu \"{when}\", dùng auto, always, hoặc một khoảng như 15m")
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

/// Dạng `tên` hoặc `tên(…)`, dù có hàm tên đó hay không.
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
    let function = Function::named(name).ok_or_else(|| format!("không có hàm tên {name}"))?;
    if !function.takes(args.len()) {
        return Err(match function.args {
            "" => format!("hàm {name} không nhận gì trong ngoặc"),
            args => format!("hàm {name} viết là {name}({args})"),
        });
    }
    Ok(Call { function, args })
}

/// Đọc `('chữ', "chữ", tên biến)`.
fn arguments(text: &str) -> Result<Vec<Argument>, String> {
    let inside = text
        .strip_prefix('(')
        .and_then(|text| text.strip_suffix(')'))
        .ok_or("thiếu dấu ngoặc đóng")?;
    if inside.trim().is_empty() {
        return Ok(vec![]);
    }
    split(inside, ',').into_iter().map(argument).collect()
}

fn argument(text: &str) -> Result<Argument, String> {
    let text = text.trim();
    let Some(quote @ ('\'' | '"')) = text.chars().next() else {
        return match text {
            "" => Err("có dấu phẩy thừa trong ngoặc".to_owned()),
            name => Ok(Argument::Variable(name.to_owned())),
        };
    };
    let mut value = String::new();
    let mut letters = text[1..].chars();
    while let Some(letter) = letters.next() {
        if letter == quote {
            return match letters.as_str() {
                "" => Ok(Argument::Text(value)),
                more => Err(format!("thừa chữ sau dấu nháy đóng: {more}")),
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
    Err("thiếu dấu nháy đóng".to_owned())
}

/// Cắt ở mọi `separator` nằm ngoài dấu nháy và ngoài ngoặc. Dấu nháy chỉ có nghĩa ở trong ngoặc, vì
/// tên biến và câu hỏi được phép có nó: `{{?Today's code}}`.
fn split(text: &str, separator: char) -> Vec<&str> {
    let mut parts = vec![];
    let mut start = 0;
    let mut depth = 0_u32;
    let mut quote = None;
    let mut escaped = false;
    // Phần ruột của một cặp ngoặc thì mở đầu đã ở trong ngoặc rồi.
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
