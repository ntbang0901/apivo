//! Write any string as a string literal of each language, so that reading it back gives the original.
//!
//! This is the only place deciding whether user data can break out into code.

use std::fmt::Write;

/// Backslash before `special`, and write control characters with `control`.
fn escaped(text: &str, special: &[char], control: impl Fn(u32) -> String) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            // U+2028 and U+2029 are line breaks in old JavaScript and many editors.
            c if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') => {
                out += &control(c as u32);
            }
            c if special.contains(&c) => {
                out.push('\\');
                out.push(c);
            }
            c => out.push(c),
        }
    }
    out
}

fn u4(code: u32) -> String {
    format!("\\u{code:04x}")
}

fn braced(code: u32) -> String {
    format!("\\u{{{code:x}}}")
}

fn bytes(code: u32, show: impl Fn(u8) -> String) -> String {
    let text = char::from_u32(code).unwrap_or_default().to_string();
    text.bytes().map(show).collect()
}

/// Write all three digits, so a following digit is not read as part of it.
fn octal(code: u32) -> String {
    bytes(code, |byte| format!("\\{byte:03o}"))
}

/// Control characters that a verbatim string would not survive copy and paste with.
fn is_odd(text: &str) -> bool {
    text.chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
}

/// One string per line, with its line break.
pub(super) fn by_line(text: &str, quote: impl Fn(&str) -> String) -> Vec<String> {
    match text {
        "" => vec![quote("")],
        text => text.split_inclusive('\n').map(quote).collect(),
    }
}

/// Bash and zsh.
pub(super) fn shell(text: &str) -> String {
    if is_odd(text) {
        // A command argument cannot hold a NUL character.
        let text = text.replace('\0', "");
        return format!("$'{}'", escaped(&text, &['\''], octal));
    }
    format!("'{}'", text.replace('\'', r"'\''"))
}

pub(super) fn shell_double(text: &str) -> String {
    if is_odd(text) {
        return shell(text);
    }
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '\\' | '"' | '$' | '`' => {
                out.push('\\');
                out.push(c);
            }
            // `!` inside double quotes recalls history, even after a backslash.
            '!' => out.push_str("\"'!'\""),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub(super) fn js(text: &str) -> String {
    format!("'{}'", escaped(text, &['\''], u4))
}

/// A JavaScript multi-line string written exactly as the user sees it.
pub(super) fn js_text(text: &str) -> String {
    if !text.contains('\n') {
        return js(text);
    }
    let lines: Vec<_> = text
        .split('\n')
        .map(|line| escaped(line, &['`'], u4).replace("${", "\\${"))
        .collect();
    format!("`{}`", lines.join("\n"))
}

/// Java, C# and Go write single-line strings alike.
pub(super) fn java(text: &str) -> String {
    format!("\"{}\"", escaped(text, &['"'], u4))
}

pub(super) fn kotlin(text: &str) -> String {
    format!("\"{}\"", escaped(text, &['"', '$'], u4))
}

pub(super) fn csharp_text(text: &str) -> String {
    if !text.contains('\n') || is_odd(text) {
        return java(text);
    }
    format!("@\"{}\"", text.replace('"', "\"\""))
}

/// C and the C parts of Objective-C.
pub(super) fn c(text: &str) -> String {
    // Two adjacent question marks may become another character under the trigraph rules.
    format!("\"{}\"", escaped(text, &['"'], octal).replace("??", "?\\?"))
}

pub(super) fn go_text(text: &str) -> String {
    let raw = text.contains('\n') && !text.contains(['`', '\u{feff}']) && !is_odd(text);
    if raw { format!("`{text}`") } else { java(text) }
}

pub(super) fn dart(text: &str) -> String {
    format!("'{}'", escaped(text, &['\'', '$'], u4))
}

pub(super) fn python(text: &str) -> String {
    format!("'{}'", escaped(text, &['\''], u4))
}

/// PHP and Ruby single-quoted strings have only two characters to escape, line breaks can stay.
fn literal(text: &str) -> String {
    format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"))
}

pub(super) fn php(text: &str) -> String {
    if is_odd(text) {
        return format!("\"{}\"", escaped(text, &['"', '$'], braced));
    }
    literal(text)
}

pub(super) fn ruby(text: &str) -> String {
    if is_odd(text) {
        return format!("\"{}\"", escaped(text, &['"', '#'], u4));
    }
    literal(text)
}

pub(super) fn rust(text: &str) -> String {
    let raw = !is_odd(text) && text.contains(['\n', '"', '\\']);
    if !raw {
        return format!("\"{}\"", escaped(text, &['"'], braced));
    }
    let mut hashes = "#".to_owned();
    while text.contains(&format!("\"{hashes}")) {
        hashes.push('#');
    }
    format!("r{hashes}\"{text}\"{hashes}")
}

pub(super) fn swift(text: &str) -> String {
    format!("\"{}\"", escaped(text, &['"'], braced))
}

pub(super) fn swift_text(text: &str) -> String {
    if !text.contains('\n') {
        return swift(text);
    }
    let lines: Vec<_> = text
        .split('\n')
        .map(|line| escaped(line, &[], braced).replace("\"\"\"", "\\\"\"\""))
        .collect();
    format!("\"\"\"\n{}\n\"\"\"", lines.join("\n"))
}

pub(super) fn ocaml(text: &str) -> String {
    let raw = !is_odd(text) && text.contains(['\n', '"', '\\']) && !text.contains("|body}");
    if raw {
        return format!("{{body|{text}|body}}");
    }
    let decimal = |code| bytes(code, |byte| format!("\\{byte:03}"));
    format!("\"{}\"", escaped(text, &['"'], decimal))
}

/// `cmd.exe` on Windows. The string opens with `^"` so cmd never treats the inside as quoted,
/// and every character it treats specially is escaped with `^`. The receiving program still sees an ordinary
/// pair of quotes, read by the Windows backslash rules.
pub(super) fn cmd(text: &str) -> String {
    let text = text.replace('\0', "").replace("\r\n", "\n");
    let mut quoted = String::new();
    let mut slashes = 0;
    for c in text.chars() {
        match c {
            '\\' => slashes += 1,
            // Backslashes before a quote are doubled, then one more escapes the quote.
            '"' => {
                quoted.extend(std::iter::repeat_n('\\', slashes * 2 + 1));
                slashes = 0;
                quoted.push('"');
                continue;
            }
            _ => {
                quoted.extend(std::iter::repeat_n('\\', slashes));
                slashes = 0;
                quoted.push(c);
                continue;
            }
        }
    }
    quoted.extend(std::iter::repeat_n('\\', slashes * 2));
    let mut out = String::from("^\"");
    for c in quoted.chars() {
        match c {
            // An empty line after `^` is one line break inside the string.
            '\n' => out.push_str("^\n\n"),
            '&' | '|' | '<' | '>' | '^' | '"' | '(' | ')' | '%' | '!' => {
                out.push('^');
                out.push(c);
            }
            c => out.push(c),
        }
    }
    out.push_str("^\"");
    out
}

/// PowerShell treats curly quotes as quotes too.
pub(super) fn powershell(text: &str) -> String {
    let odd = is_odd(text);
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '\'' | '‘' | '’' | '‚' | '‛' if !odd => out.extend([c, c]),
            '"' | '“' | '”' | '„' if odd => out.extend([c, c]),
            '$' | '`' if odd => out.extend(['`', c]),
            '\n' if odd => out += "`n",
            '\r' => out += "`r",
            '\n' | '\t' => out.push(c),
            c if c.is_control() => {
                let _ = write!(out, "$([char]{})", c as u32);
            }
            c => out.push(c),
        }
    }
    let mark = if odd { '"' } else { '\'' };
    format!("{mark}{out}{mark}")
}

/// R cannot write a NUL character.
pub(super) fn r(text: &str) -> String {
    let text = text.replace('\0', "");
    let lines: Vec<_> = text
        .split('\n')
        .map(|line| escaped(line, &['"'], u4))
        .collect();
    format!("\"{}\"", lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HARD: &str =
        "Tiếng Việt 🙂 \"kép\" 'đơn' `huyền` \\ $x ${y} #{z} %s\n\tdòng 2 \u{1b}1\r\n";

    #[test]
    fn plain_text_is_only_wrapped_in_quotes() {
        for (shown, expected) in [
            (shell("a b"), "'a b'"),
            (js("a b"), "'a b'"),
            (java("a b"), "\"a b\""),
            (rust("a b"), "\"a b\""),
            (ocaml("a b"), "\"a b\""),
            (powershell("a b"), "'a b'"),
        ] {
            assert_eq!(shown, expected);
        }
    }

    #[test]
    fn the_shell_cannot_run_anything_inside_a_string() {
        assert_eq!(shell("a'; rm -rf $x"), r"'a'\''; rm -rf $x'");
        assert_eq!(shell("a\r'b"), r"$'a\r\'b'");
        assert_eq!(
            shell_double("\"$(x)\" `y` \\ !"),
            "\"\\\"\\$(x)\\\" \\`y\\` \\\\ \"'!'\"\""
        );
    }

    /// Read back as cmd and then as a C program on Windows: drop `^`, then split quoted arguments.
    fn read_by_windows(written: &str) -> String {
        let mut after_cmd = String::new();
        let mut chars = written.chars().peekable();
        while let Some(c) = chars.next() {
            if c != '^' {
                after_cmd.push(c);
                continue;
            }
            match chars.next() {
                // A line break after `^` is dropped, the next character (the empty line) is kept.
                Some('\n') => after_cmd.extend(chars.next()),
                Some(other) => after_cmd.push(other),
                None => {}
            }
        }
        let inner = &after_cmd[1..after_cmd.len() - 1];
        let mut out = String::new();
        let mut slashes = 0;
        for c in inner.chars() {
            match c {
                '\\' => slashes += 1,
                '"' => {
                    assert_eq!(slashes % 2, 1, "quote not escaped: {written}");
                    out.extend(std::iter::repeat_n('\\', slashes / 2));
                    out.push('"');
                    slashes = 0;
                }
                c => {
                    out.extend(std::iter::repeat_n('\\', slashes));
                    out.push(c);
                    slashes = 0;
                }
            }
        }
        assert_eq!(
            slashes % 2,
            0,
            "a backslash swallows the closing quote: {written}"
        );
        out.extend(std::iter::repeat_n('\\', slashes / 2));
        out
    }

    #[test]
    fn cmd_gives_the_program_exactly_what_was_written() {
        for text in [
            "",
            "a b",
            "{\"tên\": \"Phở\"}",
            "%PATH% 100% !x! a^b & del | more > x < y (z)",
            "C:\\thư mục\\",
            "\\\"",
            "một\nhai\n",
        ] {
            assert_eq!(read_by_windows(&cmd(text)), text, "{text:?}");
        }
    }

    #[test]
    fn interpolation_is_switched_off() {
        assert_eq!(kotlin("$a ${b}"), r#""\$a \${b}""#);
        assert_eq!(dart("$a 'b'"), r"'\$a \'b\''");
        assert_eq!(ruby("#{a}"), "'#{a}'");
        assert_eq!(ruby("#{a}\r"), "\"\\#{a}\\r\"");
        assert_eq!(php("$a\r"), "\"\\$a\\r\"");
        assert_eq!(js_text("${a}\n`b` \\n"), "`\\${a}\n\\`b\\` \\\\n`");
        assert_eq!(swift("\\(a)"), "\"\\\\(a)\"");
        assert_eq!(powershell("$a'b’"), "'$a''b’’'");
        assert_eq!(powershell("$a\r\u{1b}\""), "\"`$a`r$([char]27)\"\"\"");
    }

    #[test]
    fn raw_strings_never_end_early() {
        assert_eq!(rust("a\"# \"## b"), "r###\"a\"# \"## b\"###");
        assert_eq!(ocaml("a \"b\" |body} c"), "\"a \\\"b\\\" |body} c\"");
        assert_eq!(go_text("a\n`b`"), "\"a\\n`b`\"");
        assert_eq!(csharp_text("a\n\"b\""), "@\"a\n\"\"b\"\"\"");
        assert_eq!(swift_text("a\n\"\"\"b"), "\"\"\"\na\n\\\"\"\"b\n\"\"\"");
    }

    #[test]
    fn control_characters_are_spelled_out() {
        assert_eq!(c("\u{1b}1"), "\"\\0331\"");
        assert_eq!(c("a??/"), "\"a?\\?/\"");
        assert_eq!(java("\u{1b}"), "\"\\u001b\"");
        assert_eq!(python("\0"), "'\\u0000'");
        assert_eq!(rust("\u{1b}"), "\"\\u{1b}\"");
        assert_eq!(ocaml("\u{1b}"), "\"\\027\"");
        assert_eq!(js("a\u{2028}"), "'a\\u2028'");
    }

    #[test]
    fn no_language_writes_control_characters_as_they_are() {
        let quotes: [fn(&str) -> String; 18] = [
            shell,
            shell_double,
            js,
            js_text,
            java,
            kotlin,
            csharp_text,
            c,
            go_text,
            dart,
            python,
            php,
            ruby,
            rust,
            swift,
            swift_text,
            ocaml,
            powershell,
        ];
        for quote in quotes.into_iter().chain([r as fn(&str) -> String]) {
            let shown = quote(HARD);
            assert!(!shown.contains(['\r', '\u{1b}']), "{shown}");
            assert!(shown.contains("Tiếng Việt 🙂"), "{shown}");
        }
    }

    #[test]
    fn text_is_cut_after_each_line_break() {
        assert_eq!(by_line("a\nb\n", java), ["\"a\\n\"", "\"b\\n\""]);
        assert_eq!(by_line("", java), ["\"\""]);
    }
}
