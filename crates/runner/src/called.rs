//! The requests a script runs with `pm.execution.runRequest`. A name that is only known while the
//! script runs is not guessed.

const CALL: &str = "pm.execution.runRequest";

/// The ID or name written in each call, in the order they appear. A call inside a comment or a string
/// does not count.
pub(crate) fn called_by(script: &str) -> Vec<&str> {
    calls(script).0
}

/// Whether some call only picks its request while the script runs, so nothing can name it beforehand.
pub(crate) fn chooses_while_running(script: &str) -> bool {
    calls(script).1
}

fn calls(script: &str) -> (Vec<&str>, bool) {
    let mut found = vec![];
    let mut is_chosen_later = false;
    let mut at = 0;
    // Whether the previous character belongs to a name, so `xpm.execution` is not taken for a call.
    let mut in_word = false;
    while let Some(next) = script[at..].chars().next() {
        let rest = &script[at..];
        let skipped = if rest.starts_with("//") {
            rest.find('\n').unwrap_or(rest.len())
        } else if rest.starts_with("/*") {
            rest.find("*/").map_or(rest.len(), |end| end + 2)
        } else if let Some((_, length)) = literal(rest) {
            length
        } else if !in_word && rest.starts_with(CALL) {
            let after = &rest[CALL.len()..];
            if !after.starts_with(is_in_word) {
                let argument = after.trim_start().strip_prefix('(').map(str::trim_start);
                let name = argument.and_then(literal).map(|(name, _)| name);
                match name.filter(|name| !name.contains("${")) {
                    Some(name) => found.push(name),
                    None => is_chosen_later = true,
                }
            }
            CALL.len()
        } else {
            next.len_utf8()
        };
        in_word = skipped == next.len_utf8() && (is_in_word(next) || next == '.');
        at += skipped;
    }
    (found, is_chosen_later)
}

fn is_in_word(letter: char) -> bool {
    letter.is_alphanumeric() || "_$".contains(letter)
}

/// The quoted string at the start of `text` and the bytes it takes. An unclosed single or double quote
/// ends with its line, so a stray quote in a regular expression does not hide the rest.
fn literal(text: &str) -> Option<(&str, usize)> {
    let quote = text
        .chars()
        .next()
        .filter(|c| matches!(c, '\'' | '"' | '`'))?;
    let mut letters = text.char_indices().skip(1);
    while let Some((at, letter)) = letters.next() {
        if letter == '\\' {
            letters.next();
        } else if letter == quote {
            return Some((&text[1..at], at + 1));
        } else if letter == '\n' && quote != '`' {
            return Some((&text[1..at], at));
        }
    }
    Some((&text[1..], text.len()))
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
    fn calls_that_never_happen_or_cannot_be_read_are_left_out() {
        for script in [
            "// pm.execution.runRequest('a')",
            "/* pm.execution.runRequest('a') */",
            "log(\"pm.execution.runRequest('a')\")",
            "log(`run pm.execution.runRequest('a')`)",
            "pm.execution.runRequest(name)",
            "pm.execution.runRequest(`Sign ${in}`)",
            "xpm.execution.runRequest('a')",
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
        ] {
            assert!(chooses_while_running(script), "{script}");
        }
        for script in [
            "pm.execution.runRequest('a')",
            "// pm.execution.runRequest(name)",
            "log('pm.execution.runRequest(name)')",
            "xpm.execution.runRequest(name)",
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
}
