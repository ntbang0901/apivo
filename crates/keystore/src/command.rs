//! An external command typed by the user. It is split into arguments before `{name}` is replaced
//! and runs without a shell, so a name with any characters is still a single argument.

use serde_json::Value;

use crate::{
    CommandStore as Config, Keeper, Place, Reach, Sessions, Store, Trouble, TroubleKind,
    cache::Fetched, process::Run, value::extract,
};

pub(crate) const NAME: &str = "{name}";

/// Splits a command line on spaces, understanding single quotes, double quotes and `\`. Nothing is
/// expanded.
pub(crate) fn split(line: &str) -> Result<Vec<String>, Trouble> {
    let mut words = vec![];
    let mut word: Option<String> = None;
    let mut quote = None;
    let mut letters = line.chars();
    while let Some(letter) = letters.next() {
        match (letter, quote) {
            (close, Some(open)) if close == open => quote = None,
            ('\\', None) => {
                let next = letters.next().unwrap_or('\\');
                word.get_or_insert_default().push(next);
            }
            ('\\', Some('"')) => match letters.next() {
                Some(next @ ('"' | '\\')) => word.get_or_insert_default().push(next),
                next => {
                    let word = word.get_or_insert_default();
                    word.push('\\');
                    word.extend(next);
                }
            },
            ('"' | '\'', None) => {
                quote = Some(letter);
                word.get_or_insert_default();
            }
            (space, None) if space.is_whitespace() => words.extend(word.take()),
            (other, _) => word.get_or_insert_default().push(other),
        }
    }
    if quote.is_some() {
        return Err(Trouble::other("the command line has an unclosed quote"));
    }
    words.extend(word);
    match words.first() {
        Some(program) if !program.contains(NAME) && !program.is_empty() => Ok(words),
        _ => Err(Trouble::other(
            "the command line must start with a program name, not a placeholder",
        )),
    }
}

/// A command line that splits correctly and has a `{name}` placeholder.
pub fn check_line(line: &str) -> Result<Vec<String>, Trouble> {
    let words = split(line)?;
    if !words.iter().skip(1).any(|word| word.contains(NAME)) {
        return Err(Trouble::other(
            "the command line has no {name} placeholder for the location",
        ));
    }
    Ok(words)
}

pub(crate) async fn read(
    keeper: &Keeper,
    store: &Store,
    config: &Config,
    place: &Place,
    sessions: &dyn Sessions,
) -> Result<Fetched, Trouble> {
    let name = place.path.as_str();
    // The program would read it as a flag, for example to change its config file.
    if name.starts_with('-') {
        return Err(Trouble::other("the location must not start with -"));
    }
    let words = check_line(&config.line)?;
    let Some((program, args)) = words.split_first() else {
        return Err(Trouble::other("no command line typed yet"));
    };
    let args: Vec<String> = args.iter().map(|arg| arg.replace(NAME, name)).collect();
    let run = Run {
        program,
        args: &args,
        env: &[],
        without: &[],
        what: format!("{program} ({name})"),
    };
    let output = keeper.run(store, run, sessions).await?;
    if output.code != Some(0) {
        let why = match output.stderr.as_str() {
            "" => String::new(),
            text => format!(": {text}"),
        };
        return Err(Trouble::other(format!(
            "the command exited with code {}{why}",
            output.code.unwrap_or(-1)
        )));
    }
    let mut text = String::from_utf8(output.stdout)
        .map_err(|_| Trouble::other("the command printed something that is not text"))?;
    if text.ends_with('\n') {
        text.pop();
        if text.ends_with('\r') {
            text.pop();
        }
    }
    let field = config.field.trim();
    if !field.is_empty() {
        text = extract(&Value::String(text), Some(field))?;
    }
    if text.is_empty() {
        return Err(Trouble::missing("the command finished but printed nothing"));
    }
    Ok(Fetched::plain(Value::String(text)))
}

/// The command is not run, because there is no name to try yet.
pub(crate) fn check(keeper: &Keeper, config: &Config) -> Result<Reach, Trouble> {
    let words = split(&config.line)?;
    let program = words.first().map(String::as_str).unwrap_or_default();
    let found = crate::locate(program, &(keeper.search_path)(false)).ok_or_else(|| {
        Trouble::new(
            TroubleKind::NoTool,
            format!("the command \"{program}\" was not found on this machine"),
        )
    })?;
    Ok(Reach {
        signed_in: true,
        detail: format!("Found the command {}", found.display()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_like_a_shell_without_expanding_anything() {
        let words = split(r#"security find -s "{name} của tôi" -w 'a b' c\ d "" $HOME"#).unwrap();
        assert_eq!(
            words,
            [
                "security",
                "find",
                "-s",
                "{name} của tôi",
                "-w",
                "a b",
                "c d",
                "",
                "$HOME"
            ]
        );
        assert!(split("a 'b").is_err());
        assert!(split("{name} a").is_err());
        assert!(split("   ").is_err());
    }
}
