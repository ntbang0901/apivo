//! `s1post from-newman`: đổi một lệnh Newman thành lệnh `s1post` tương đương.

use std::ffi::OsString;

use anyhow::Result;
use clap::Parser;
use s1post_runner::{MASK, Redactor};
use serde_json::json;

use crate::{args::Cli, fail::Fail, newman, output::print};

pub fn run(typed: &[String], as_json: bool) -> Result<u8> {
    let (command, notes) = translate(typed)?;
    if as_json {
        let body = json!({"command": command, "notes": notes});
        print(format!("{body:#}\n").as_bytes())?;
    } else {
        for note in &notes {
            crate::note(note);
        }
        print(format!("{command}\n").as_bytes())?;
    }
    Ok(0)
}

fn translate(typed: &[String]) -> Result<(String, Vec<String>)> {
    // Cả lệnh đặt trong một cặp nháy cũng được, như khi chép từ file CI.
    let words = match typed {
        [line] => split(line),
        _ => typed.to_vec(),
    };
    let start = words.iter().position(|word| {
        word == "newman" || word.ends_with("/newman") || word.starts_with("newman@")
    });
    let rest = &words[start.map_or(0, |at| at + 1)..];
    let Some((verb, rest)) = rest.split_first() else {
        return Err(Fail::usage("cần một lệnh dạng newman run <COLLECTION> …").into());
    };
    if verb != "run" {
        return Err(Fail::usage(format!("chỉ đổi được newman run, không phải \"{verb}\"")).into());
    }
    let args = ["s1post", "run"].iter().map(|one| one.to_string());
    let args = args.chain(rest.iter().cloned()).map(OsString::from);
    let (kept, mut notes) = newman::accept(args);
    let kept: Vec<String> = kept
        .iter()
        .map(|word| word.to_string_lossy().into_owned())
        .collect();
    if let Err(error) = Cli::try_parse_from(&kept) {
        return Err(Fail::usage(format!(
            "lệnh này còn chỗ s1post không hiểu: {}",
            crate::usage::explain(&error)
        ))
        .into());
    }
    if rest.iter().any(|word| word.contains("api.getpostman.com")) {
        notes.push(
            "địa chỉ của Postman cần khóa API. Nhập một lần bằng s1post import rồi chạy từ workspace"
                .to_owned(),
        );
    }
    let command = hidden(&kept, &mut notes);
    Ok((command, notes))
}

/// Ghép lại thành một dòng shell, giá trị trông như bí mật đổi thành biến của shell.
fn hidden(words: &[String], notes: &mut Vec<String>) -> String {
    let redactor = Redactor::new();
    let mut previous = "";
    let mut out = vec![];
    for word in words {
        let pair = matches!(previous, "--env-var" | "--global-var")
            .then(|| word.split_once('='))
            .flatten();
        let secret = pair.filter(|(name, value)| {
            !value.starts_with('$') && redactor.field(name, value).contains(MASK)
        });
        out.push(match secret {
            Some((name, _)) => {
                let variable: String = name
                    .chars()
                    .map(|c| match c.is_ascii_alphanumeric() {
                        true => c.to_ascii_uppercase(),
                        false => '_',
                    })
                    .collect();
                notes.push(format!(
                    "giá trị của {name} không chép lại, đặt nó vào biến môi trường {variable}"
                ));
                format!("{name}=\"${variable}\"")
            }
            None if uses_shell_variable(word) => expanding(word),
            None => quoted(word),
        });
        previous = word;
    }
    out.join(" ")
}

fn quoted(word: &str) -> String {
    let plain = !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_alphanumeric() || "-_./=:,@%+".contains(c));
    match plain {
        true => word.to_owned(),
        false => format!("'{}'", word.replace('\'', r"'\''")),
    }
}

/// `$TOKEN` hay `${TOKEN}`, là thứ shell sẽ thay lúc chạy.
fn uses_shell_variable(word: &str) -> bool {
    let mut parts = word.split('$').skip(1);
    parts.any(|rest| rest.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_' || c == '{'))
}

/// Trong nháy đơn thì shell không thay biến, nên lệnh sẽ gửi đi đúng chữ "$TOKEN".
fn expanding(word: &str) -> String {
    let mut text = String::new();
    for c in word.chars() {
        if matches!(c, '"' | '\\' | '`') {
            text.push('\\');
        }
        text.push(c);
    }
    format!("\"{text}\"")
}

/// Tách như shell: nháy đơn, nháy kép, và dấu `\` trước xuống dòng.
fn split(line: &str) -> Vec<String> {
    let mut words = vec![];
    let mut word: Option<String> = None;
    let mut quote = None;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(open), c) if c == open => quote = None,
            (Some('\''), c) => word.get_or_insert_default().push(c),
            (_, '\\') => match chars.next() {
                Some('\n') | None => {}
                Some(next) => word.get_or_insert_default().push(next),
            },
            (Some(_), c) => word.get_or_insert_default().push(c),
            (None, '"' | '\'') => {
                quote = Some(c);
                word.get_or_insert_default();
            }
            (None, c) if c.is_whitespace() => words.extend(word.take()),
            (None, c) => word.get_or_insert_default().push(c),
        }
    }
    words.extend(word);
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(line: &str) -> (String, usize) {
        let (command, notes) = translate(&[line.to_owned()]).unwrap();
        (command, notes.len())
    }

    #[test]
    fn a_newman_line_becomes_the_same_run() {
        for (line, command, notes) in [
            (
                "npx newman run col.json -e env.json --folder 'Đơn hàng' -r cli,htmlextra",
                "s1post run col.json -e env.json --folder 'Đơn hàng' -r cli",
                1,
            ),
            (
                "newman run \"my col.json\" \\\n  --env-var \"password=mk 9\" --delay-request 100 -k",
                "s1post run 'my col.json' --env-var password=\"$PASSWORD\" --delay-request 100 -k",
                1,
            ),
            (
                "newman run c.json --env-var token=$TOKEN",
                "s1post run c.json --env-var \"token=$TOKEN\"",
                0,
            ),
            (
                r#"newman run c.json --env-var 'url=http://${HOST}/"a"' --folder 'giá $5'"#,
                r#"s1post run c.json --env-var "url=http://${HOST}/\"a\"" --folder 'giá $5'"#,
                0,
            ),
        ] {
            assert_eq!(said(line), (command.to_owned(), notes), "{line}");
        }
        assert!(translate(&["newman version".to_owned()]).is_err());
        assert!(translate(&["newman run c.json --lạ".to_owned()]).is_err());
    }
}
