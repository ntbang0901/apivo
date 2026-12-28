//! What old Newman commands often carry and s1post does not need: skipped with a note, instead of refusing the command.

use std::ffi::OsString;

use clap::ValueEnum;

use crate::args::ReporterKind;

/// Splits off what s1post understands, and the notes.
pub fn accept(args: impl IntoIterator<Item = OsString>) -> (Vec<OsString>, Vec<String>) {
    let mut kept = vec![];
    let mut notes = vec![];
    let mut args = args.into_iter().peekable();
    kept.extend(args.next());
    let is_run = args.peek().is_some_and(|command| command == "run");
    while let Some(arg) = args.next() {
        let text = arg.to_string_lossy().into_owned();
        if !is_run || text == "--" {
            kept.push(arg);
            kept.extend(args);
            break;
        }
        let (flag, mut value) = match text.split_once('=') {
            Some((flag, value)) => (flag.to_owned(), Some(value.to_owned())),
            None => (text, None),
        };
        // As in Newman, the next word is the flag's value, unless it is a flag too.
        let mut value = || {
            let is_value = |next: &OsString| !next.to_string_lossy().starts_with('-');
            value.take().or_else(|| {
                let next = args.next_if(is_value);
                next.map(|next| next.to_string_lossy().into_owned())
            })
        };
        if flag == "--postman-api-key" {
            value();
            notes.push(format!(
                "ignored {flag}: s1post does not download anything from the Postman service"
            ));
        } else if is_unknown_option(&flag) {
            value();
            notes.push(format!("ignored {flag}: s1post has no such option"));
        } else if matches!(flag.as_str(), "-r" | "--reporters") {
            let given = value().unwrap_or_default();
            // "html=report.html" is a mistyped flag, not an unknown report; skipping it would lose the report.
            let targets = |kind: &str| {
                kind.split_once('=')
                    .is_some_and(|(kind, _)| is_reporter(kind))
            };
            if given.split(',').any(|kind| targets(kind.trim())) {
                kept.extend([flag.into(), given.into()]);
                continue;
            }
            let (known, unknown): (Vec<&str>, Vec<&str>) = given
                .split(',')
                .map(str::trim)
                .partition(|kind| is_reporter(kind));
            let kinds = ReporterKind::value_variants().iter();
            let kinds: Vec<_> = kinds.map(ReporterKind::name).collect();
            notes.extend(unknown.iter().filter(|kind| !kind.is_empty()).map(|kind| {
                let kinds = kinds.join(", ");
                format!("ignored the \"{kind}\" report, s1post only has: {kinds}")
            }));
            if !known.is_empty() {
                kept.extend([flag.into(), known.join(",").into()]);
            }
        } else {
            kept.push(arg);
        }
    }
    (kept, notes)
}

fn is_reporter(name: &str) -> bool {
    ReporterKind::from_str(name, true).is_ok()
}

/// A `--reporter-<report>-<option>` flag of an unknown report, or an option that does not exist here.
fn is_unknown_option(flag: &str) -> bool {
    let Some(option) = flag.strip_prefix("--reporter-") else {
        return false;
    };
    let is_export = option.strip_suffix("-export").is_some_and(is_reporter);
    let screen = [
        "silent",
        "show-timestamps",
        "no-summary",
        "no-failures",
        "no-assertions",
        "no-success-assertions",
        "no-console",
        "no-banner",
    ];
    !is_export && !screen.contains(&option.strip_prefix("cli-").unwrap_or(option))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn accepted(typed: &str) -> (String, usize) {
        let args = typed.split(' ').map(OsString::from);
        let (kept, notes) = accept(args);
        let kept: Vec<_> = kept.iter().map(|arg| arg.to_str().unwrap()).collect();
        (kept.join(" "), notes.len())
    }

    #[test]
    fn old_commands_lose_only_what_has_no_meaning_here() {
        for (typed, kept, notes) in [
            ("s1post run c -r cli,json", "s1post run c -r cli,json", 0),
            ("s1post run c -r cli,htmlextra", "s1post run c -r cli", 1),
            (
                "s1post run c -r html=a.html",
                "s1post run c -r html=a.html",
                0,
            ),
            (
                "s1post run c --reporters=htmlextra -k",
                "s1post run c -k",
                1,
            ),
            (
                "s1post run c --reporter-htmlextra-export x.html --reporter-htmlextra-darkTheme -k",
                "s1post run c -k",
                2,
            ),
            ("s1post run --postman-api-key=K c", "s1post run c", 1),
            (
                "s1post run c --reporter-json-export a --reporter-cli-no-summary --reporter-no-banner",
                "s1post run c --reporter-json-export a --reporter-cli-no-summary --reporter-no-banner",
                0,
            ),
            ("s1post run c --reporter", "s1post run c --reporter", 0),
            (
                "s1post send u --reporter-x-y",
                "s1post send u --reporter-x-y",
                0,
            ),
        ] {
            assert_eq!(accepted(typed), (kept.to_owned(), notes), "{typed}");
        }
        let (_, notes) = accept(["s1post", "run", "--postman-api-key", "KEY"].map(Into::into));
        assert!(!notes[0].contains("KEY"));
    }
}
