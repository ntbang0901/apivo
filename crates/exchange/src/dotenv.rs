use s1post_model::{ModelError, parse_dotenv};
use s1post_store::{EnvironmentDoc, VariableDoc};

use crate::{Beside, Bundle, Chosen, Format, Source, Unreadable, text::decode};

/// `id` of this format, so the importer knows the values must stay on this machine.
pub const DOTENV: &str = "dotenv";

/// A project's `.env` file into an environment.
pub struct Dotenv;

impl Format for Dotenv {
    fn id(&self) -> &'static str {
        DOTENV
    }

    fn name(&self) -> &'static str {
        ".env"
    }

    fn recognizes(&self, source: &Source) -> bool {
        if source.name.is_empty() {
            return looks_like_dotenv(&source.head());
        }
        let name = source.name.to_ascii_lowercase();
        name == ".env" || name.starts_with(".env.") || name.ends_with(".env")
    }

    fn read(&self, source: &Source, _: &Chosen, _: &dyn Beside) -> Result<Bundle, Unreadable> {
        let mut variables: Vec<VariableDoc> = vec![];
        for (name, value) in parse_dotenv(&decode(source.bytes)).map_err(unreadable)? {
            let doc = VariableDoc {
                secret: looks_secret(&name, &value),
                ..VariableDoc::new(name, value)
            };
            match variables.iter_mut().find(|known| known.name == doc.name) {
                Some(known) => *known = doc,
                None => variables.push(doc),
            }
        }
        let mut bundle = Bundle::default();
        for variable in &variables {
            let text = variable
                .value
                .as_ref()
                .and_then(|value| value.as_str())
                .unwrap_or_default();
            if text.contains("${") {
                bundle.note(
                    variable.name.clone(),
                    "values that refer to another variable with ${…} are kept as text. To use the other \
                    variable's value, write {{variable name}} instead",
                );
            }
        }
        bundle.environments.push(EnvironmentDoc {
            name: environment_name(source.name),
            variables,
            ..EnvironmentDoc::default()
        });
        Ok(bundle)
    }
}

/// Pasted text has no file name, so every line has to look like `NAME=value` to be accepted.
fn looks_like_dotenv(text: &str) -> bool {
    let mut lines = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .peekable();
    let is_pair = |line: &str| {
        let line = line.strip_prefix("export ").unwrap_or(line);
        line.split_once('=').is_some_and(|(name, _)| {
            let name = name.trim();
            name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c))
        })
    };
    lines.peek().is_some() && lines.all(is_pair)
}

/// `.env.staging` and `staging.env` are both "staging".
fn environment_name(file: &str) -> String {
    let short = file
        .strip_prefix(".env.")
        .or_else(|| file.strip_suffix(".env"))
        .filter(|name| !name.is_empty());
    match short {
        Some(name) => name.to_owned(),
        None => ".env".to_owned(),
    }
}

/// The original message has the line number inside the sentence; split it out so the UI can point at the line.
fn unreadable(error: ModelError) -> Unreadable {
    let whole = error.to_string();
    let placed = whole
        .strip_prefix(".env file, line ")
        .and_then(|rest| rest.split_once(": "))
        .and_then(|(line, reason)| Some((line.parse().ok()?, reason)));
    match placed {
        Some((line, reason)) => Unreadable {
            message: reason.to_owned(),
            at: Some((line, 1)),
        },
        None => Unreadable::new(whole),
    }
}

/// Guess whether a variable is secret, by its name or because the value is a URL with a password.
pub fn looks_secret(name: &str, value: &str) -> bool {
    const WORDS: [&str; 16] = [
        "token",
        "key",
        "secret",
        "password",
        "passwd",
        "pass",
        "pwd",
        "passphrase",
        "credential",
        "credentials",
        "apikey",
        "accesskey",
        "secretkey",
        "privatekey",
        "accesstoken",
        "jwt",
    ];
    let mut words = vec![String::new()];
    let mut after_lower = false;
    for c in name.chars() {
        // `clientSecret` is two words, `APIKEY` is one.
        if !c.is_alphanumeric() || (c.is_uppercase() && after_lower) {
            words.push(String::new());
        }
        if c.is_alphanumeric()
            && let Some(word) = words.last_mut()
        {
            word.extend(c.to_lowercase());
        }
        after_lower = c.is_lowercase() || c.is_ascii_digit();
    }
    // Many names are written without word breaks, such as `clientsecret`.
    let joined = |word: &String| {
        let ends = ["secret", "password", "passwd", "token"];
        ends.iter().any(|end| word.ends_with(end))
    };
    words
        .iter()
        .any(|word| WORDS.contains(&word.as_str()) || joined(word))
        || has_password(value)
}

fn has_password(value: &str) -> bool {
    let Some((_, rest)) = value.split_once("://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    host.rsplit_once('@')
        .and_then(|(user, _)| user.split_once(':'))
        .is_some_and(|(_, password)| !password.is_empty())
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, json};

    use super::*;
    use crate::Alone;

    fn read(name: &str, text: &str) -> Result<Bundle, Unreadable> {
        let source = Source {
            name,
            bytes: text.as_bytes(),
        };
        Dotenv.read(&source, &Chosen::new(&[], &Map::new()), &Alone)
    }

    #[test]
    fn a_dotenv_file_becomes_an_environment_with_secrets_marked() {
        let bundle = read(
            ".env.staging",
            "# máy thử\nexport HOST=https://thu.vn\nCLIENT_SECRET='bí mật 😀'\nTRỐNG=\nHOST=https://moi.vn\n",
        )
        .unwrap();
        let environment = &bundle.environments[0];
        assert_eq!(environment.name, "staging");
        let rows: Vec<_> = environment
            .variables
            .iter()
            .map(|one| (one.name.as_str(), one.value.clone().unwrap(), one.secret))
            .collect();
        assert_eq!(
            rows,
            [
                ("HOST", json!("https://moi.vn"), false),
                ("CLIENT_SECRET", json!("bí mật 😀"), true),
                ("TRỐNG", json!(""), false),
            ]
        );
        assert_eq!(bundle.notes, []);
    }

    #[test]
    fn the_name_comes_from_the_file() {
        for (file, name) in [
            (".env", ".env"),
            ("prod.env", "prod"),
            (".env.local", "local"),
            ("", ".env"),
        ] {
            assert_eq!(read(file, "A=1").unwrap().environments[0].name, name);
        }
    }

    #[test]
    fn a_broken_line_is_pointed_at_without_showing_its_content() {
        let error = read(".env", "A=1\nMẬT KHẨU=xyz123").unwrap_err();
        assert_eq!(error.at, Some((2, 1)));
        assert!(!error.message.contains("xyz123"), "{}", error.message);
        assert!(!error.message.contains(".env file"), "{}", error.message);
    }

    #[test]
    fn a_value_built_from_other_variables_is_reported() {
        let bundle = read(".env", "URL=${HOST}/v1").unwrap();
        assert_eq!(bundle.notes[0].place, "URL");
    }

    #[test]
    fn pasted_text_is_only_accepted_when_every_line_is_a_pair() {
        let accepts = |text: &str| {
            Dotenv.recognizes(&Source {
                name: "",
                bytes: text.as_bytes(),
            })
        };
        assert!(accepts("A=1\n# note\n\nexport B_C='x y'"));
        assert!(!accepts("https://a.b/?x=1"));
        assert!(!accepts("curl https://a.b -d x=1"));
        assert!(!accepts("{\"a\": \"b=c\"}"));
        assert!(!accepts("# only a comment"));
        assert!(!accepts(""));
    }

    #[test]
    fn secrets_are_guessed_from_whole_words() {
        for name in [
            "API_KEY",
            "clientSecret",
            "DB_PASS",
            "ADMIN-PWD",
            "APIKEY",
            "aws.credentials",
            "JWT",
            "casclientsecret",
            "dbpassword",
            "refreshtoken",
        ] {
            assert!(looks_secret(name, "x"), "{name}");
        }
        for name in [
            "KEYCLOAK_HOST",
            "PASSENGER_COUNT",
            "AUTHOR",
            "MONKEY",
            "HOST",
            "",
        ] {
            assert!(!looks_secret(name, "x"), "{name}");
        }
        assert!(looks_secret(
            "DATABASE_URL",
            "postgres://lan:m%40t@db:5432/x"
        ));
        assert!(!looks_secret(
            "DATABASE_URL",
            "postgres://db:5432/x?a=b:c@d"
        ));
    }
}
