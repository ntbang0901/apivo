//! The check table is written as `pm.test` calls at the end of the after-response script, so it runs the
//! same in the app, on the command line and in the exported collection.

mod before;
mod path;
mod row;
mod why;

use crate::{CheckDoc, ExampleDoc, compact};

pub use row::{CheckNote, describe};

/// The comments that frame a block and name what it is.
#[derive(PartialEq)]
struct Marks {
    begin: &'static str,
    rows: &'static str,
    end: &'static str,
    about: &'static str,
    /// Opens the wrapper of a script that has a `return`.
    guard: &'static str,
}

const MARKS: Marks = Marks {
    begin: "// apivo:checks:begin",
    rows: "// apivo:checks:rows ",
    end: "// apivo:checks:end",
    about: "// Written by the check table in apivo. Editing it by hand turns it into a plain script.",
    guard: "/* apivo:checks:always */ try { ",
};

/// Blocks in collections exported under the earlier name of the app. Read, never written.
const EARLIER_MARKS: Marks = Marks {
    begin: "// s1post:checks:begin",
    rows: "// s1post:checks:rows ",
    end: "// s1post:checks:end",
    about: "// Written by the check table in s1post. Editing it by hand turns it into a plain script.",
    guard: "/* s1post:checks:always */ try { ",
};

/// A script with a top-level `return` would leave before reaching the table, exactly when a bad response
/// needs checking most. Wrapping it keeps the table running. The opening sits on the same line as the
/// script, so errors still point at the right line number.
const GUARDED: &str = "\n} finally {\n";
const GUARD_END: &str = "\n}";

/// The functions the generated code calls. Only those actually called are copied into the script.
const RUNTIME: &str = include_str!("runtime.js");

/// Which language the text of a block is in.
#[derive(Clone, Copy, PartialEq)]
enum Wording {
    Current,
    /// Blocks already in users' files from before messages were English.
    Before,
}

/// The JavaScript that runs the enabled rows.
pub fn script(rows: &[CheckDoc], examples: &[ExampleDoc]) -> String {
    worded_script(rows, examples, Wording::Current)
}

fn worded_script(rows: &[CheckDoc], examples: &[ExampleDoc], wording: Wording) -> String {
    let tests: Vec<String> = rows
        .iter()
        .filter(|row| row.enabled)
        .map(|row| row::test(row, examples, wording))
        .collect();
    let mut script = String::from(";(() => {\n");
    for test in &tests {
        script.push_str(test);
        script.push('\n');
    }
    let runtime = match wording {
        Wording::Current => RUNTIME,
        Wording::Before => before::RUNTIME,
    };
    for function in needed(&tests.join("\n"), runtime) {
        script.push_str(function);
        script.push('\n');
    }
    script.push_str("})();");
    script
}

/// The user's script, then the block that runs the table when the table has rows.
pub(super) fn with_checks(user: &str, rows: &[CheckDoc], examples: &[ExampleDoc]) -> String {
    if rows.is_empty() {
        return user.to_owned();
    }
    let block = block(rows, examples, Wording::Current, &MARKS);
    if user.is_empty() {
        return block;
    }
    if returns(user) {
        return format!("{}{user}{GUARDED}{block}{GUARD_END}", MARKS.guard);
    }
    format!("{user}\n{block}")
}

/// Only looks for the word `return`, so one inside a function counts too: an extra wrap changes nothing.
fn returns(script: &str) -> bool {
    let is_name = |c: char| c.is_alphanumeric() || matches!(c, '_' | '$' | '.');
    script.match_indices("return").any(|(at, word)| {
        let before = script[..at].chars().next_back();
        let after = script[at + word.len()..].chars().next();
        !before.is_some_and(is_name) && !after.is_some_and(is_name)
    })
}

fn block(rows: &[CheckDoc], examples: &[ExampleDoc], wording: Wording, marks: &Marks) -> String {
    // Disabled rows and unknown keys are kept too, so importing again loses nothing.
    let kept = compact::to_value(&rows)
        .map(|rows| one_line(&rows.to_string()))
        .unwrap_or_default();
    let code = worded_script(rows, examples, wording);
    let about = match wording {
        Wording::Current => marks.about,
        Wording::Before => before::ABOUT,
    };
    let Marks {
        begin,
        rows: kept_as,
        end,
        ..
    } = marks;
    format!("{begin}\n{about}\n{kept_as}{kept}\n{code}\n{end}")
}

/// The test names the generated block in `source` will report, each with its row's key. A block edited by
/// hand is the user's own script and belongs to no table.
pub(super) fn reported(source: &str, examples: &[ExampleDoc]) -> Vec<(String, String)> {
    let Some((_, rows, wording)) = split_worded(source, examples) else {
        return vec![];
    };
    let enabled = rows.iter().filter(|row| row.enabled);
    enabled
        .map(|row| row::reported(row, examples, wording))
        .collect()
}

/// Whether any row in `source` compares against a saved example.
pub(super) fn needs_examples(source: &str) -> bool {
    kept_rows(source).is_some_and(|rows| rows.iter().any(|row| row.check == "example"))
}

fn kept_rows(block: &str) -> Option<Vec<CheckDoc>> {
    let kept = block.lines().rev().find_map(|line| {
        let earlier = || line.strip_prefix(EARLIER_MARKS.rows);
        line.strip_prefix(MARKS.rows).or_else(earlier)
    });
    serde_json::from_str(kept?).ok()
}

/// Separates the generated block from the script. `None` when there is no block, or it was edited by
/// hand, or code was added after it.
pub fn split(source: &str, examples: &[ExampleDoc]) -> Option<(String, Vec<CheckDoc>)> {
    split_worded(source, examples).map(|(user, rows, _)| (user, rows))
}

fn split_worded(source: &str, examples: &[ExampleDoc]) -> Option<(String, Vec<CheckDoc>, Wording)> {
    let source = source.replace("\r\n", "\n");
    let start_of = |marks: &Marks| source.rfind(marks.begin);
    let (start, marks) = [&MARKS, &EARLIER_MARKS]
        .into_iter()
        .filter_map(|marks| Some((start_of(marks)?, marks)))
        .max_by_key(|(start, _)| *start)?;
    let (user, found) = source.split_at(start);
    let rows = kept_rows(found).filter(|rows| !rows.is_empty())?;
    let found = found.trim_end();
    // Text after the block that wraps the script has to be allowed for.
    let body = found.strip_suffix(GUARD_END);
    let wording = [Wording::Current, Wording::Before]
        .into_iter()
        .find(|&wording| {
            let block = block(&rows, examples, wording, marks);
            found == block || body == Some(block.as_str())
        })?;
    let block = block(&rows, examples, wording, marks);
    if found == block && user.is_empty() {
        return Some((String::new(), rows, wording));
    }
    let guarded = user
        .strip_prefix(marks.guard)
        .and_then(|user| user.strip_suffix(GUARDED));
    let user = match guarded {
        Some(user) if found.strip_suffix(GUARD_END) == Some(&block) => user,
        _ if found == block => user.strip_suffix('\n')?,
        _ => return None,
    };
    Some((user.to_owned(), rows, wording))
}

/// JSON text that can be written on one line of JavaScript.
fn one_line(json: &str) -> String {
    json.replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
        .replace('<', "\\u003c")
}

/// The functions of `runtime` that `code` calls, directly or not.
fn needed(code: &str, runtime: &'static str) -> Vec<&'static str> {
    let functions: Vec<(&str, &str)> = functions(runtime).collect();
    let mut wanted = vec![false; functions.len()];
    let mut pending = vec![code];
    while let Some(code) = pending.pop() {
        for (index, (name, body)) in functions.iter().enumerate() {
            if !wanted[index] && calls(code, name) {
                wanted[index] = true;
                pending.push(body);
            }
        }
    }
    let kept = functions.iter().zip(wanted).filter(|(_, wanted)| *wanted);
    kept.map(|((_, body), _)| *body).collect()
}

fn functions(runtime: &'static str) -> impl Iterator<Item = (&'static str, &'static str)> {
    let starts: Vec<usize> = runtime
        .match_indices("\nfunction ")
        .map(|(at, _)| at + 1)
        .collect();
    let ends = starts.clone().into_iter().skip(1).chain([runtime.len()]);
    starts.into_iter().zip(ends).filter_map(|(start, end)| {
        let body = runtime[start..end].trim_end();
        let name = body.strip_prefix("function ")?.split_once('(')?.0;
        Some((name, body))
    })
}

/// Whether `code` mentions function `name` as a name of its own.
fn calls(code: &str, name: &str) -> bool {
    let is_name = |c: char| c.is_alphanumeric() || c == '_' || c == '.';
    code.match_indices(name).any(|(at, _)| {
        let ahead = &code[..at];
        // `a.name` is a property of something else, while `...name` is still this function.
        let is_part = ahead.chars().next_back().is_some_and(is_name) && !ahead.ends_with("...");
        let after = code[at + name.len()..].chars().next();
        !is_part && after.is_some_and(|c| matches!(c, '(' | ')' | ','))
    })
}
