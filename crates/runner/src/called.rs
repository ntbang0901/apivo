//! The requests a script runs with `pm.execution.runRequest`. A name that is only known while the
//! script runs is not guessed.

const CALL: &str = "runRequest";

/// After these words a `/` starts a regular expression, not a division.
const BEFORE_VALUE: [&str; 12] = [
    "return", "typeof", "case", "in", "of", "delete", "void", "throw", "await", "yield", "else",
    "do",
];

/// The ID or name written in each call, in the order they appear. A call inside a comment or a string
/// does not count.
pub(crate) fn called_by(script: &str) -> Vec<&str> {
    calls(script).0
}

/// Whether some call only picks its request while the script runs, so nothing can name it beforehand.
pub(crate) fn chooses_while_running(script: &str) -> bool {
    calls(script).1
}

/// However the script reaches the function, through a variable or by taking `execution` apart, its name
/// has to be written somewhere, so the name alone is looked for.
fn calls(script: &str) -> (Vec<&str>, bool) {
    let mut found = vec![];
    let mut is_chosen_later = false;
    if !script.contains("execution") {
        return (found, is_chosen_later);
    }
    // The braces open inside each `${` being read, the innermost template last.
    let mut templates: Vec<usize> = vec![];
    let mut in_template = false;
    let mut is_after_value = false;
    let mut before = ' ';
    let mut at = 0;
    while let Some(next) = script[at..].chars().next() {
        let rest = &script[at..];
        if in_template {
            at += match next {
                '\\' => 1 + rest[1..].chars().next().map_or(0, char::len_utf8),
                '$' if rest.starts_with("${") => {
                    templates.push(0);
                    (in_template, is_after_value, before) = (false, false, '{');
                    2
                }
                _ => {
                    in_template = next != '`';
                    next.len_utf8()
                }
            };
            continue;
        }
        if next.is_whitespace() {
            at += next.len_utf8();
            continue;
        }
        if rest.starts_with("//") {
            at += rest.find('\n').unwrap_or(rest.len());
            continue;
        }
        if rest.starts_with("/*") {
            at += rest.find("*/").map_or(rest.len(), |end| end + 2);
            continue;
        }
        let (length, is_value) = if is_in_word(next) {
            let end = rest.find(|letter| !is_in_word(letter));
            let word = &rest[..end.unwrap_or(rest.len())];
            if word == CALL {
                match named(&rest[CALL.len()..], before) {
                    Named::Written(name) => found.push(name),
                    Named::Later => is_chosen_later = true,
                    Named::Nothing => {}
                }
            }
            (word.len(), !BEFORE_VALUE.contains(&word))
        } else {
            match next {
                '\'' | '"' => (quoted(rest).1, true),
                '`' => {
                    in_template = true;
                    (1, true)
                }
                '/' if !is_after_value => (regex(rest), true),
                '{' => {
                    if let Some(open) = templates.last_mut() {
                        *open += 1;
                    }
                    (1, false)
                }
                '}' => {
                    match templates.last_mut() {
                        Some(0) => {
                            templates.pop();
                            in_template = true;
                        }
                        Some(open) => *open -= 1,
                        None => {}
                    }
                    (1, false)
                }
                _ => (next.len_utf8(), matches!(next, ')' | ']')),
            }
        };
        (is_after_value, before) = (is_value, next);
        at += length;
    }
    (found, is_chosen_later)
}

enum Named<'a> {
    Written(&'a str),
    Later,
    /// `const { runRequest } = pm.execution` only gives it a name.
    Nothing,
}

fn named(after: &str, before: char) -> Named<'_> {
    let after = after.trim_start();
    if before != '.' && after.starts_with(['}', ',']) {
        return Named::Nothing;
    }
    let argument = after.strip_prefix('(').map(str::trim_start);
    let name = argument
        .filter(|argument| argument.starts_with(['\'', '"', '`']))
        .map(|argument| quoted(argument).0);
    match name.filter(|name| !name.contains("${") && !name.contains('\\')) {
        Some(name) => Named::Written(name),
        None => Named::Later,
    }
}

fn is_in_word(letter: char) -> bool {
    letter.is_alphanumeric() || "_$".contains(letter)
}

/// The string at the start of `text`, which begins with its quote, and the bytes it takes. An unclosed
/// single or double quote ends with its line, so it does not hide the rest.
fn quoted(text: &str) -> (&str, usize) {
    let mut letters = text.char_indices();
    let quote = letters.next().map(|(_, quote)| quote);
    while let Some((at, letter)) = letters.next() {
        if letter == '\\' {
            letters.next();
        } else if Some(letter) == quote {
            return (&text[1..at], at + 1);
        } else if letter == '\n' && quote != Some('`') {
            return (&text[1..at], at);
        }
    }
    (&text[1..], text.len())
}

/// The bytes of the regular expression at the start of `text`, or of its `/` when it is not one.
fn regex(text: &str) -> usize {
    let mut letters = text.char_indices().skip(1);
    let mut in_class = false;
    while let Some((at, letter)) = letters.next() {
        match letter {
            '\\' => {
                letters.next();
            }
            '[' => in_class = true,
            ']' => in_class = false,
            '/' if !in_class => return at + 1,
            '\n' => return 1,
            _ => {}
        }
    }
    1
}

#[cfg(test)]
mod tests {
    use super::{called_by, chooses_while_running};

    #[test]
    fn literal_names_and_ids_are_found() {
        let script = "const a = await pm.execution.runRequest('Sign in');\n\
                      await pm.execution.runRequest (\n  \"9f2c\", { variables: {} });\n\
                      if (x) pm.execution.runRequest(`Đăng nhập`)";
        assert_eq!(called_by(script), ["Sign in", "9f2c", "Đăng nhập"]);
    }

    #[test]
    fn a_call_is_found_however_the_script_reaches_the_function() {
        for script in [
            "const { execution } = pm;\nawait execution.runRequest('a')",
            "const e = pm.execution; e.runRequest('a')",
            "const { runRequest } = pm.execution; runRequest('a')",
            "pm\n  .execution\n  .runRequest('a')",
            "pm['execution'].runRequest('a')",
            "log(`got ${(await pm.execution.runRequest('a')).code} and ${`x${1}`}`)",
            "const f = `${ {a: `}`}.a }`; pm.execution.runRequest('a')",
        ] {
            assert_eq!(called_by(script), ["a"], "{script}");
        }
    }

    #[test]
    fn calls_that_never_happen_or_cannot_be_read_are_left_out() {
        for script in [
            "// pm.execution.runRequest('a')",
            "/* pm.execution.runRequest('a') */",
            "log(\"pm.execution.runRequest('a')\")",
            "log(`run pm.execution.runRequest('a')`)",
            "pm.execution.runRequest(name)",
            "pm.execution.runRequest(`Sign ${in}`)",
            "client.runRequest('a')",
            "pm.execution.runRequest(",
        ] {
            assert!(called_by(script).is_empty(), "{script}");
        }
    }

    #[test]
    fn a_call_whose_name_is_not_written_down_is_noticed() {
        for script in [
            "pm.execution.runRequest(name)",
            "pm.execution.runRequest(`Sign ${in}`)",
            "const run = pm.execution.runRequest; run('a')",
            "const { runRequest } = pm.execution; runRequest(name)",
            "pm['execution'].runRequest(name)",
            "log(`${await pm.execution.runRequest(name)}`)",
        ] {
            assert!(chooses_while_running(script), "{script}");
        }
        for script in [
            "pm.execution.runRequest('a')",
            "// pm.execution.runRequest(name)",
            "log('pm.execution.runRequest(name)')",
            "client.runRequest(name)",
            "const { runRequest } = pm.execution; runRequest('a')",
            "pm.execution.runRequestLater(name)",
        ] {
            assert!(!chooses_while_running(script), "{script}");
        }
    }

    #[test]
    fn a_stray_quote_does_not_hide_the_lines_below() {
        let script = "const q = /'/g;\nawait pm.execution.runRequest('a');";
        assert_eq!(called_by(script), ["a"]);
    }

    #[test]
    fn a_regular_expression_does_not_hide_the_code_after_it() {
        for script in [
            "x = url.replace(/\\/*$/, ''); pm.execution.runRequest('a')",
            "if (/[/'\"`]/.test(url)) pm.execution.runRequest('a')",
            "const half = (a + b) / 2, third = c / 3; pm.execution.runRequest('a')",
            "function is(x) { return /^https?:\\/\\//.test(x) }; pm.execution.runRequest('a')",
        ] {
            assert_eq!(called_by(script), ["a"], "{script}");
        }
    }
}
