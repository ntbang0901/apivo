use icu_normalizer::ComposingNormalizerBorrowed;

const LONGEST: usize = 200;

/// The name as stored. Two keyboards typing the same accented letter can produce different bytes.
pub fn vault_name(text: &str) -> String {
    ComposingNormalizerBorrowed::new_nfc()
        .normalize(text.trim())
        .into_owned()
}

/// The error is a sentence for the user.
pub fn check_vault_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        Err("the name cannot be empty".into())
    } else if name.contains(['{', '}']) || name.contains(char::is_control) {
        Err("the name cannot contain braces or line breaks".into())
    } else if name.chars().count() > LONGEST {
        Err(format!(
            "the name cannot be longer than {LONGEST} characters"
        ))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_must_survive_being_written_in_a_request() {
        for name in ["Khóa Stripe", "a.b/c:d", "日本"] {
            assert!(check_vault_name(name).is_ok(), "{name}");
        }
        for name in ["", "a}b", "{{x", "hai\ndòng", &"x".repeat(201)] {
            assert!(check_vault_name(name).is_err(), "{name}");
        }
    }
}
