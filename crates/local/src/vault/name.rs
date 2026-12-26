use icu_normalizer::ComposingNormalizerBorrowed;

const LONGEST: usize = 200;

/// Tên như được lưu. Hai bàn phím gõ cùng một chữ có dấu có thể cho hai chuỗi byte khác nhau.
pub fn vault_name(text: &str) -> String {
    ComposingNormalizerBorrowed::new_nfc()
        .normalize(text.trim())
        .into_owned()
}

/// Lỗi là câu nói cho người dùng.
pub fn check_vault_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        Err("tên không được để trống".into())
    } else if name.contains(['{', '}']) || name.contains(char::is_control) {
        Err("tên không được có dấu ngoặc nhọn hay xuống dòng".into())
    } else if name.chars().count() > LONGEST {
        Err(format!("tên không được dài quá {LONGEST} ký tự"))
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
