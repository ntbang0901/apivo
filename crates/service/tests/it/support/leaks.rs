//! Checks whether a value leaked anywhere.

use std::{fs, path::PathBuf};

use base64::{Engine, prelude::BASE64_STANDARD};

/// Finds every spelling of the value someone digging through files could read.
pub fn assert_nowhere(text: &[u8], value: &str, place: &str) {
    let percent: String = url::form_urlencoded::byte_serialize(value.as_bytes()).collect();
    for form in [value.to_owned(), BASE64_STANDARD.encode(value), percent] {
        let found = text.windows(form.len()).any(|part| part == form.as_bytes());
        assert!(!found, "{place} holds {form}");
    }
}

pub fn assert_not_on_disk(dir: PathBuf, value: &str) {
    let mut waiting = vec![dir];
    while let Some(dir) = waiting.pop() {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                waiting.push(path);
            } else {
                assert_nowhere(
                    &fs::read(&path).unwrap(),
                    value,
                    &path.display().to_string(),
                );
            }
        }
    }
}
