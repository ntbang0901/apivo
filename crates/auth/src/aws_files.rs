//! Reads the `credentials` and `config` files in a folder like `~/.aws`.

use std::path::Path;

use crate::AuthError;

pub(crate) struct Section {
    pub name: String,
    /// Lowercase name.
    values: Vec<(String, String)>,
}

impl Section {
    pub fn get(&self, key: &str) -> Option<&str> {
        let found = self.values.iter().rfind(|(known, _)| known == key);
        found
            .map(|(_, value)| value.as_str())
            .filter(|value| !value.is_empty())
    }
}

pub(crate) struct AwsFiles {
    /// `credentials` comes before `config`. A profile may be in both.
    pub profiles: Vec<Section>,
    /// The `[sso-session name]` sections.
    pub sessions: Vec<Section>,
}

impl AwsFiles {
    pub fn read(directory: &Path) -> Result<Self, AuthError> {
        let credentials = read(directory, "credentials", |name| Some(name.to_string()))?;
        let config = read(directory, "config", |name| {
            named(name, "profile")
                // In the config file only `default` is written without the word `profile`.
                .or_else(|| (name == "default").then(|| name.to_string()))
        })?;
        if credentials.is_none() && config.is_none() {
            return Err(AuthError::Invalid(format!(
                "there is no credentials or config file in {}",
                directory.display()
            )));
        }
        let sessions = read(directory, "config", |name| named(name, "sso-session"))?;
        Ok(Self {
            profiles: credentials.into_iter().chain(config).flatten().collect(),
            sessions: sessions.unwrap_or_default(),
        })
    }

    pub fn names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self.profiles.iter().map(|s| s.name.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        names
    }

    pub fn profile(&self, name: &str) -> Vec<&Section> {
        self.profiles.iter().filter(|s| s.name == name).collect()
    }
}

/// `profile "company"` becomes `company`.
fn named(section: &str, kind: &str) -> Option<String> {
    let (first, name) = section.split_once(char::is_whitespace)?;
    (first == kind).then(|| name.trim().trim_matches(['"', '\'']).to_string())
}

/// `None` when there is no file. `name` turns the bracketed name into a profile name; `None` skips it.
fn read(
    directory: &Path,
    file: &str,
    name: impl Fn(&str) -> Option<String>,
) -> Result<Option<Vec<Section>>, AuthError> {
    let path = directory.join(file);
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(AuthError::Invalid(format!(
                "could not read {}: {error}",
                path.display()
            )));
        }
    };
    let text = String::from_utf8_lossy(&bytes);
    Ok(Some(parse(text.trim_start_matches('\u{feff}'), name)))
}

fn parse(text: &str, name: impl Fn(&str) -> Option<String>) -> Vec<Section> {
    let mut sections: Vec<Section> = vec![];
    let mut skipping = true;
    let mut nested = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with(['#', ';']) {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix('[') {
            let inside = rest.split(']').next().unwrap_or(rest).trim();
            let found = name(inside);
            skipping = found.is_none();
            nested = false;
            sections.extend(found.map(|name| Section {
                name,
                values: vec![],
            }));
            continue;
        }
        let (Some((key, value)), Some(section), false) =
            (trimmed.split_once('='), sections.last_mut(), skipping)
        else {
            continue;
        };
        // Indented lines after `s3 =` are sub-settings of s3, not of the profile.
        if nested && line.starts_with([' ', '\t']) {
            continue;
        }
        let value = without_comment(value).trim().to_string();
        nested = value.is_empty();
        section.values.push((key.trim().to_lowercase(), value));
    }
    sections
}

/// A trailing comment needs whitespace before it, because a secret key may contain `#`.
fn without_comment(value: &str) -> &str {
    let mut after_space = false;
    for (at, letter) in value.char_indices() {
        if after_space && matches!(letter, '#' | ';') {
            return &value[..at];
        }
        after_space = letter.is_whitespace();
    }
    value
}
