use crate::ModelError;

/// Reads a `.env` file: `export`, quotes, comments, multiline values inside double quotes.
///
/// `#` only starts a comment after whitespace, as in a shell: `URL=http://h/#a` stays whole.
/// Order and duplicate keys are kept; the later one wins.
pub fn parse_dotenv(text: &str) -> Result<Vec<(String, String)>, ModelError> {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let mut pairs = vec![];
    let mut rest = text.as_str();
    while !rest.is_empty() {
        // Only count lines when there is an error: counting on every line makes long files very slow.
        let start = text.len() - rest.len();
        let fail = |reason| error(text[..start].matches('\n').count() + 1, reason);
        let (current, after) = rest.split_once('\n').unwrap_or((rest, ""));
        let trimmed = current.trim_start();
        if trimmed.trim_end().is_empty() || trimmed.starts_with('#') {
            rest = after;
            continue;
        }
        let exported = trimmed
            .strip_prefix("export")
            .filter(|name| name.starts_with([' ', '\t']))
            .map(str::trim_start);
        let body = exported.unwrap_or(trimmed);
        let Some((name, _)) = body.split_once('=') else {
            if exported.is_some() {
                rest = after;
                continue;
            }
            return Err(fail("missing `=`"));
        };
        let name = name.trim();
        if name.is_empty() || name.contains(char::is_whitespace) {
            return Err(fail("the variable name is empty or has spaces"));
        }
        // The first `=` of `rest` sits right after the name, so what follows is the value, possibly multiline.
        let value = rest.split_once('=').map_or("", |(_, value)| value);
        let (value, next) = read_value(value).map_err(fail)?;
        pairs.push((name.to_owned(), value));
        rest = next;
    }
    Ok(pairs)
}

/// Reads the value and returns the text from the next line on.
fn read_value(text: &str) -> Result<(String, &str), &'static str> {
    let start = text.trim_start_matches([' ', '\t']);
    let quote = start
        .chars()
        .next()
        .filter(|c| matches!(c, '"' | '\'' | '`'));
    let Some(quote) = quote else {
        let (line, next) = text.split_once('\n').unwrap_or((text, ""));
        return Ok((strip_comment(line).trim().to_owned(), next));
    };
    let text = start;
    let mut value = String::new();
    let mut chars = text[1..].char_indices();
    while let Some((at, c)) = chars.next() {
        if c == quote {
            let after = &text[1 + at + 1..];
            let (tail, next) = after.split_once('\n').unwrap_or((after, ""));
            let tail = tail.trim();
            if tail.is_empty() || tail.starts_with('#') {
                return Ok((value, next));
            }
            return Err("unexpected text after the closing quote");
        }
        if c != '\\' || quote != '"' {
            value.push(c);
            continue;
        }
        match chars.next() {
            Some((_, 'n')) => value.push('\n'),
            Some((_, 'r')) => value.push('\r'),
            Some((_, 't')) => value.push('\t'),
            Some((_, c @ ('"' | '\\' | '$'))) => value.push(c),
            Some((_, other)) => value.extend(['\\', other]),
            None => break,
        }
    }
    Err("missing closing quote")
}

fn strip_comment(line: &str) -> &str {
    let mut previous = '=';
    for (at, c) in line.char_indices() {
        if c == '#' && previous.is_whitespace() {
            return &line[..at];
        }
        previous = c;
    }
    line
}

/// The message leaves out the line content, because `.env` files often hold secrets.
fn error(line: usize, reason: &str) -> ModelError {
    ModelError::Shape(format!(".env file, line {line}: {reason}"))
}
