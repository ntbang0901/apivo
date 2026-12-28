//! Prints what `lint` found: for people, for CI and for spreadsheets.

use std::{env, path::Path};

use anyhow::Result;
use s1post_shared::workspace::real;
use s1post_store::id_from;
use serde_json::{Value, json};

use super::{Problem, count};
use crate::{
    args::{LintArgs, LintFormat, Severity},
    manage::{find, out::Out},
    text::clean,
};

/// Paths that can be typed back from here, so editors and CI open the right file.
fn shown(root: &Path, file: &str) -> String {
    let full = root.join(file);
    let here = env::current_dir().map(|here| real(&here));
    match here
        .ok()
        .and_then(|here| full.strip_prefix(here).ok().map(Path::to_owned))
    {
        Some(short) => find::relative_of(&short),
        None => full.display().to_string(),
    }
}

pub(super) fn report(
    args: &LintArgs,
    root: &Path,
    out: &Out,
    problems: &[Problem],
    fixed: usize,
) -> Result<()> {
    let root = real(root);
    let name = |severity| match severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
    };
    match args.format {
        // The exit code still says it all, so --silent turns the CI formats off too.
        Some(_) if out.silent => Ok(()),
        Some(LintFormat::Csv) => {
            let cell = |text: &str| {
                // Spreadsheets run cells starting with = + - @ as formulas.
                let guard = if text.starts_with(['=', '+', '-', '@']) {
                    "'"
                } else {
                    ""
                };
                let text = format!("{guard}{text}").replace('"', "\"\"");
                match text.contains([',', '"', '\n', '\r']) {
                    true => format!("\"{text}\""),
                    false => text,
                }
            };
            let rows = problems.iter().map(|one| {
                format!(
                    "{},{},{},{},{},{}\n",
                    cell(&shown(&root, &one.file)),
                    one.line,
                    one.column,
                    name(one.severity),
                    cell(&one.code),
                    cell(&one.message)
                )
            });
            let text = format!(
                "file,line,column,severity,code,message\n{}",
                rows.collect::<String>()
            );
            crate::output::print(text.as_bytes())
        }
        Some(LintFormat::Github) => {
            let escape = |text: &str| {
                text.replace('%', "%25")
                    .replace('\r', "%0D")
                    .replace('\n', "%0A")
            };
            let property = |text: &str| escape(text).replace(':', "%3A").replace(',', "%2C");
            let lines: String = problems
                .iter()
                .map(|one| {
                    format!(
                        "::{} file={},line={},col={}::{}\n",
                        name(one.severity),
                        property(&shown(&root, &one.file)),
                        one.line,
                        one.column,
                        escape(&one.message)
                    )
                })
                .collect();
            crate::output::print(lines.as_bytes())
        }
        Some(LintFormat::Gitlab) => {
            let all: Vec<Value> = problems
                .iter()
                .map(|one| {
                    let path = shown(&root, &one.file);
                    let print = id_from(&format!("{path} {} {}", one.line, one.message));
                    json!({
                        "description": one.message,
                        "check_name": one.code,
                        "fingerprint": print,
                        "severity": if one.severity == Severity::Error { "major" } else { "minor" },
                        "location": {"path": path, "lines": {"begin": one.line}},
                    })
                })
                .collect();
            crate::output::print(format!("{:#}\n", Value::from(all)).as_bytes())
        }
        None => {
            let findings: Vec<Value> = problems
                .iter()
                .map(|one| {
                    json!({
                        "file": one.file,
                        "line": one.line,
                        "column": one.column,
                        "severity": name(one.severity),
                        "code": one.code,
                        "message": one.message,
                        "fixable": one.fixable,
                    })
                })
                .collect();
            let all = json!({
                "findings": findings,
                "errors": count(problems, Severity::Error),
                "warnings": count(problems, Severity::Warning),
                "fixed": fixed,
            });
            out.emit(&all, || {
                let lines = problems.iter().map(|one| {
                    let warning = match one.severity {
                        Severity::Warning => "warning: ",
                        Severity::Error => "",
                    };
                    let mut at = format!(
                        "{}:{}:{}",
                        clean(&shown(&root, &one.file)),
                        one.line,
                        one.column
                    );
                    if out.color {
                        let tone = match one.severity {
                            Severity::Error => 31,
                            Severity::Warning => 33,
                        };
                        at = format!("\x1b[{tone}m{at}\x1b[0m");
                    }
                    format!("{at}: {warning}{}\n", clean(&one.message))
                });
                lines.collect()
            })
        }
    }
}
