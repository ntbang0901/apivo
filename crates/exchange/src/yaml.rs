use serde::de::DeserializeOwned;

use crate::{Unreadable, text::decode};

pub(crate) fn parse<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, Unreadable> {
    serde_saphyr::from_str(&decode(bytes)).map_err(|error| broken(&error))
}

/// A file holding several documents separated by `---`.
pub(crate) fn parse_all<T: DeserializeOwned>(bytes: &[u8]) -> Result<Vec<T>, Unreadable> {
    serde_saphyr::from_multiple(&decode(bytes)).map_err(|error| broken(&error))
}

fn broken(error: &serde_saphyr::Error) -> Unreadable {
    Unreadable {
        message: "the file is not valid YAML, or has a value of the wrong type".into(),
        at: error
            .location()
            .and_then(|at| Some((at.line().try_into().ok()?, at.column().try_into().ok()?))),
    }
}

/// The value of a top-level key, skimmed line by line to guess the format.
pub(crate) fn top_value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let value = text
        .lines()
        .find_map(|line| line.strip_prefix(key)?.strip_prefix(':'))?;
    Some(value.trim().trim_matches(['"', '\'']))
}
