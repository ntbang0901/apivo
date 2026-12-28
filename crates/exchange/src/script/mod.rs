//! Turn other apps' scripts into `pm.*`. Only names in code are renamed: strings, comments and names the user
//! declares stay. What cannot be converted is kept in the script, with a note pointing at the line.

mod assert;
mod lexer;
mod modules;
mod rewrite;
mod scope;
mod tables;

pub(crate) use lexer::{Kind, Token, tokens};

use s1post_core::APP_NAME;
use s1post_store::Scripts;

use crate::Bundle;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Dialect {
    Insomnia,
    Bruno,
    Hoppscotch,
    Thunder,
    JetBrains,
}

#[derive(Debug)]
pub(crate) struct Translated {
    pub code: String,
    /// Line counted from 1 and the leftover name of the old app.
    pub left: Vec<(usize, String)>,
}

pub(crate) fn translate(source: &str, dialect: Dialect) -> Translated {
    let mut translated = rewrite::rewrite(source, dialect);
    translated.code = rewrite::with_helpers(source, translated.code);
    translated
}

/// Translate an expression that will be placed inside another script, so without helper functions.
pub(crate) fn translate_expression(source: &str, dialect: Dialect) -> Translated {
    let mut translated = rewrite::rewrite(source, dialect);
    translated.code = translated.code.trim_end_matches(';').to_owned();
    translated
}

pub(crate) use assert::check;
pub(crate) use rewrite::with_helpers;

/// Translate both scripts of an item and record what is left.
pub(crate) fn translate_scripts(
    scripts: &mut Scripts,
    dialect: Dialect,
    place: &str,
    bundle: &mut Bundle,
) {
    for (when, script) in [
        ("pre-request", &mut scripts.before_request),
        ("post-response", &mut scripts.after_response),
    ] {
        if script.trim().is_empty() {
            script.clear();
            continue;
        }
        let translated = translate(script, dialect);
        *script = translated.code;
        if !translated.left.is_empty() {
            let left: Vec<String> = translated
                .left
                .iter()
                .map(|(line, name)| format!("{name} (line {line})"))
                .collect();
            bundle.note(
                place,
                format!(
                    "the {when} script still uses {}, which {APP_NAME} does not have yet. It was \
                     left as is; fix it by hand",
                    left.join(", ")
                ),
            );
        }
    }
}

#[cfg(test)]
mod tests;
