//! The names of the app, and the name it had before: what carries the old one is still read.

use std::ffi::OsString;

/// The app name in text users read. Must match `app/src/brand/name.ts` and `tauri.conf.json`; a UI
/// test enforces this.
pub const APP_NAME: &str = "apivo";

/// The command users type in a terminal.
pub const COMMAND: &str = "apivo";

/// The earlier name. Files, links, variables, installed commands and data folders may still carry
/// it, so it is read wherever the current name is.
pub const OLD_NAME: &str = "s1post";

/// Whether a link with this scheme is one of the app's. Links copied under the earlier name keep
/// working.
pub fn is_link_scheme(scheme: &str) -> bool {
    [COMMAND, OLD_NAME]
        .iter()
        .any(|own| own.eq_ignore_ascii_case(scheme))
}

/// The variable `APIVO_<name>`, or the one under the earlier name when only that is set. An empty
/// value counts as not set.
pub fn env_var(name: &str) -> Option<OsString> {
    env_var_from(name, |full| std::env::var_os(full))
}

fn env_var_from(name: &str, get: impl Fn(&str) -> Option<OsString>) -> Option<OsString> {
    env_names(name)
        .into_iter()
        .find_map(|full| get(&full).filter(|value| !value.is_empty()))
}

/// Both spellings of a variable, the one that wins first. For what has to withhold or clear them.
pub fn env_names(name: &str) -> [String; 2] {
    [APP_NAME, OLD_NAME].map(|app| format!("{}_{name}", app.to_uppercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(set: &[(&str, &str)]) -> Option<String> {
        env_var_from("DATA", |name| {
            let found = set.iter().find(|(key, _)| *key == name);
            found.map(|(_, value)| OsString::from(value))
        })
        .map(|value| value.into_string().unwrap())
    }

    #[test]
    fn the_variable_of_the_earlier_name_is_still_read() {
        assert_eq!(read(&[("S1POST_DATA", "/old")]).as_deref(), Some("/old"));
        assert_eq!(read(&[]), None);
    }

    #[test]
    fn the_current_name_wins_unless_it_is_empty() {
        let both = [("S1POST_DATA", "/old"), ("APIVO_DATA", "/new")];
        assert_eq!(read(&both).as_deref(), Some("/new"));
        let empty = [("S1POST_DATA", "/old"), ("APIVO_DATA", "")];
        assert_eq!(read(&empty).as_deref(), Some("/old"));
    }
}
