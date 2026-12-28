use crate::rule;

/// From this length the head and tail are shown, enough to tell which key it is without guessing the rest.
const LONG: usize = 16;
const HIDDEN: &str = "••••••";

/// Masked form of a match of a custom pattern.
pub fn mask_match(value: &str) -> String {
    mask(rule::CUSTOM, value)
}

/// The masked form to display. A password chosen by a person is hidden entirely: a few of its characters are already a lot.
pub fn mask(rule: &str, value: &str) -> String {
    if rule == rule::PRIVATE_KEY {
        return format!("PRIVATE KEY {HIDDEN}");
    }
    let is_typed = matches!(
        rule,
        rule::FIELD | rule::CONNECTION | rule::URL_PASSWORD | rule::KNOWN
    );
    let length = value.chars().count();
    if is_typed || length < LONG {
        return HIDDEN.to_owned();
    }
    let head: String = value.chars().take(4).collect();
    let tail: String = value.chars().skip(length - 2).collect();
    format!("{head}{HIDDEN}{tail}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_machine_made_keys_keep_their_ends() {
        let key = "abcdefghijklmnop-9Z";
        assert_eq!(mask("github-pat", key), "abcd••••••9Z");
        assert_eq!(mask(rule::FIELD, key), "••••••");
        assert_eq!(mask("github-pat", "ngắn"), "••••••");
        assert_eq!(mask(rule::PRIVATE_KEY, key), "PRIVATE KEY ••••••");
    }
}
