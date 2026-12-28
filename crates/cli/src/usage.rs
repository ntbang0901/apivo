use std::{error::Error as _, path::Path};

use clap::error::{ContextKind, ContextValue, Error, ErrorKind};

use crate::problem;

/// Error message for a mistyped command, worded here so that secrets are never echoed back.
pub fn explain(error: &Error) -> String {
    problem::hide(&describe(error))
}

fn describe(error: &Error) -> String {
    let arg = text(error, ContextKind::InvalidArg);
    let value = text(error, ContextKind::InvalidValue);
    let raw = value.as_str();
    let value = problem::typed(raw);
    match error.kind() {
        ErrorKind::InvalidValue if value.is_empty() => format!("missing value for {arg}"),
        ErrorKind::InvalidValue if arg.starts_with("--reporters") && raw.contains('=') => {
            format!("-r only takes report names. To write to a file use --report {value}")
        }
        ErrorKind::InvalidValue => format!(
            "invalid value \"{value}\" for {arg}, choose one of: {}",
            text(error, ContextKind::ValidValue)
        ),
        ErrorKind::ValueValidation => {
            let reason = error.source().map(ToString::to_string).unwrap_or_default();
            if arg.ends_with("VALUE>") {
                // When the "=" is forgotten, what was mistyped may be the password itself.
                return format!("{arg} {reason}");
            }
            // The reason repeats part of the value too.
            let parts = reason.split('"').map(|part| {
                let is_typed = !part.is_empty() && raw.contains(part);
                if value != raw && is_typed {
                    value
                } else {
                    part
                }
            });
            let reason = plainly(parts.collect::<Vec<_>>().join("\""));
            format!("invalid value \"{value}\" for {arg}: {reason}")
        }
        ErrorKind::UnknownArgument => {
            let what = format!("unknown option {arg}");
            with_suggestion(what, text(error, ContextKind::SuggestedArg))
        }
        ErrorKind::InvalidSubcommand => {
            let name = text(error, ContextKind::InvalidSubcommand);
            let suggestion = if Path::new(&name).is_dir() {
                format!("s1post open {name}")
            } else {
                text(error, ContextKind::SuggestedSubcommand)
            };
            let name = problem::typed(&name);
            with_suggestion(format!("unknown command \"{name}\""), suggestion)
        }
        ErrorKind::ArgumentConflict => {
            let other = text(error, ContextKind::PriorArg);
            if arg == other {
                return format!("{arg} is given twice");
            }
            format!("{arg} cannot be used with {other}")
        }
        ErrorKind::MissingRequiredArgument => format!("missing {arg}"),
        ErrorKind::TooManyValues => format!("unexpected argument \"{value}\""),
        ErrorKind::TooFewValues | ErrorKind::WrongNumberOfValues => {
            format!("wrong number of values for {arg}")
        }
        ErrorKind::InvalidUtf8 => "an argument is not valid UTF-8".to_owned(),
        _ => error.to_string(),
    }
}

/// Rewords what clap and the standard library say when the input is not a number or is out of range.
fn plainly(reason: String) -> String {
    if let Some((_, range)) = reason.split_once(" is not in ") {
        return match range.split_once("..=") {
            Some((least, most)) => format!("must be from {least} to {most}"),
            None => format!("must be {} or more", range.trim_end_matches("..")),
        };
    }
    match reason.as_str() {
        "invalid digit found in string"
        | "cannot parse integer from empty string"
        | "invalid float literal"
        | "cannot parse float from empty string" => "expected a number".to_owned(),
        "number too large to fit in target type" => "the number is too large".to_owned(),
        "number too small to fit in target type" => "the number is too small".to_owned(),
        _ => reason,
    }
}

fn with_suggestion(what: String, suggestion: String) -> String {
    if suggestion.is_empty() {
        what
    } else {
        format!("{what}, did you mean {suggestion}?")
    }
}

fn text(error: &Error, kind: ContextKind) -> String {
    match error.get(kind) {
        Some(ContextValue::String(text)) => text.clone(),
        Some(ContextValue::Strings(all)) => all.join(", "),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;
    use crate::args::Cli;

    fn said(args: &[&str]) -> String {
        let all = ["s1post"].iter().chain(args);
        explain(&Cli::try_parse_from(all).unwrap_err())
    }

    #[test]
    fn every_mistake_is_explained() {
        for (args, expected) in [
            (&["run"][..], "missing <COLLECTION>..."),
            (
                &["run", "c", "--folder"],
                "missing value for --folder <NAME>",
            ),
            (&["run", "c", "--nope"], "unknown option --nope"),
            (
                &["run", "c", "--fodler", "x"],
                "unknown option --fodler, did you mean --folder?",
            ),
            (
                &["runn", "c"],
                "unknown command \"runn\", did you mean run?",
            ),
            (
                &["run", "c", "-n", "abc"],
                "invalid value \"abc\" for --iteration-count <N>: expected a whole number, 1 or more",
            ),
            (
                &["run", "c", "--retry", "x"],
                "invalid value \"x\" for --retry <N>: expected a whole number, 0 or more",
            ),
            (
                &["run", "c", "--http", "3"],
                "invalid value \"3\" for --http <VERSION>, choose one of: 1, 2, auto",
            ),
            (
                &["run", "c", "--folder", "a", "--item", "b"],
                "--folder <NAME> cannot be used with --item <NAME>",
            ),
            (
                &["run", "c", "-r", "html=report.html"],
                "-r only takes report names. To write to a file use --report html=report.html",
            ),
            (&["send", "a", "b", "c"], "unexpected argument \"c\""),
            (
                &["search", "a", "--cursor", "x"],
                "invalid value \"x\" for --cursor <N>: expected a number",
            ),
            (
                &["search", "a", "--cursor", "99999999999999999999"],
                "invalid value \"99999999999999999999\" for --cursor <N>: the number is too large",
            ),
            (
                &["collection", "score", "a", "--min-score", "101"],
                "invalid value \"101\" for --min-score <SCORE>: must be from 0 to 100",
            ),
            (
                &["send", "a", "-d", "x", "-d", "y"],
                "--body <BODY> is given twice",
            ),
            (
                &["run", "c", "--env-var", "password:mật-1"],
                "--env-var <NAME=VALUE> must be NAME=VALUE",
            ),
            (&["send", "a", "--token=mật-1"], "unknown option --token"),
            (
                &["send", "a", "--retry", "Zx1Cv2Bn3Mq4"],
                "invalid value \"****\" for --retry <N>: expected a whole number, 0 or more",
            ),
            (
                &["send", "a", "--timeout-request", "10seconds"],
                "invalid value \"10seconds\" for --timeout-request <DURATION>: unknown unit \"seconds\", use ms, s, m or h",
            ),
            (
                &["send", "a", "--timeout-request", "9fA8a7b6c5"],
                "invalid value \"****\" for --timeout-request <DURATION>: unknown unit \"****\", use ms, s, m or h",
            ),
            (
                &["run", "c", "--report", "Zx1Cv2Bn3Mq4=a"],
                "invalid value \"****\" for --report <FORMAT=FILE>: unknown report format \"****\"",
            ),
            (
                &["send", "a", "b", "Zx1Cv2Bn3Mq4"],
                "unexpected argument \"****\"",
            ),
        ] {
            assert_eq!(said(args), expected, "{args:?}");
        }
    }
}
