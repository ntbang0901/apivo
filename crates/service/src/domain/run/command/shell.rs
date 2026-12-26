//! Ghép lệnh cho shell kiểu POSIX, thứ mà các máy CI dùng.

/// Dài hơn thế này thì mỗi cờ xuống một dòng.
const WIDTH: usize = 90;

/// Biến mà shell và hệ điều hành đặt sẵn.
const TAKEN: [&str; 15] = [
    "HOME", "HOST", "HOSTNAME", "LANG", "LOGNAME", "MAIL", "OLDPWD", "PATH", "PWD", "SHELL",
    "TERM", "TMPDIR", "TZ", "UID", "USER",
];

pub(super) struct Line {
    start: String,
    parts: Vec<String>,
}

impl Line {
    pub fn new(start: &str) -> Self {
        Self {
            start: start.to_owned(),
            parts: vec![],
        }
    }

    pub fn value(&mut self, text: &str) {
        self.start = format!("{} {}", self.start, quote(text));
    }

    pub fn switch(&mut self, name: &str) {
        self.parts.push(name.to_owned());
    }

    pub fn flag(&mut self, name: &str, value: &str) {
        // Giá trị mở đầu bằng "-" mà đứng riêng thì bị đọc thành một cờ khác.
        let joint = if value.starts_with('-') && name.starts_with("--") {
            "="
        } else {
            " "
        };
        self.parts.push(format!("{name}{joint}{}", quote(value)));
    }

    /// Đặt biến bằng giá trị của biến môi trường `holder`, để bí mật không nằm trong lệnh.
    pub fn variable(&mut self, name: &str, holder: &str) {
        self.parts
            .push(format!("--env-var {}={}", quote(name), taken_from(holder)));
    }

    /// Câu trả lời cũng nằm trong biến môi trường, không bao giờ nằm trong lệnh.
    pub fn answer(&mut self, name: &str, holder: &str) {
        self.parts
            // Viết liền bằng dấu bằng, để tên mở đầu bằng dấu gạch không bị đọc thành một cờ khác.
            .push(format!("--answer={}={}", quote(name), taken_from(holder)));
    }

    pub fn finish(self) -> String {
        let parts: usize = self.parts.iter().map(|part| part.chars().count() + 1).sum();
        let is_long = self.start.chars().count() + parts > WIDTH;
        let joint = if is_long { " \\\n  " } else { " " };
        [vec![self.start], self.parts].concat().join(joint)
    }
}

pub(super) fn quote(text: &str) -> String {
    let is_plain = |letter: char| letter.is_alphanumeric() || "-_./=:,@%+".contains(letter);
    match !text.is_empty() && text.chars().all(is_plain) {
        true => text.to_owned(),
        false => format!("'{}'", text.replace('\'', r"'\''")),
    }
}

/// Quên đặt biến môi trường thì shell báo tên biến rồi dừng, thay vì gửi đi một giá trị trống.
fn taken_from(holder: &str) -> String {
    format!("\"${{{holder}:?}}\"")
}

/// Tên biến môi trường cho biến này. Shell chỉ nhận chữ cái ASCII, số và "_".
pub(super) fn holder(name: &str, taken: &[(String, String)]) -> String {
    let letter = |letter: char| match letter.is_ascii_alphanumeric() {
        true => letter.to_ascii_uppercase(),
        false => '_',
    };
    let mut base: String = name.chars().map(letter).collect();
    if base.is_empty() || base.starts_with(|first: char| first.is_ascii_digit()) {
        base.insert(0, '_');
    }
    // Máy nào cũng có sẵn những biến này, nên lệnh sẽ lặng lẽ gửi giá trị của máy.
    if TAKEN.contains(&base.as_str()) {
        base.insert_str(0, "MY_");
    }
    let free = |name: &String| !taken.iter().any(|(_, known)| known == name);
    let numbered = (2..).map(|number| format!("{base}_{number}"));
    std::iter::once(base.clone())
        .chain(numbered)
        .find(free)
        .unwrap_or(base)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_only_what_a_shell_would_change() {
        for (text, expected) in [
            ("collections/dat-hang", "collections/dat-hang"),
            ("Khách/Xem", "Khách/Xem"),
            ("Kiểm tra nhanh", "'Kiểm tra nhanh'"),
            ("", "''"),
            ("$HOME `ls`", "'$HOME `ls`'"),
            ("it's", r"'it'\''s'"),
            ("a;b", "'a;b'"),
        ] {
            assert_eq!(quote(text), expected);
        }
    }

    #[test]
    fn each_secret_gets_its_own_holder() {
        let taken = [("api-key".to_owned(), "API_KEY".to_owned())];
        assert_eq!(holder("api-key", &[]), "API_KEY");
        assert_eq!(holder("api.key", &taken), "API_KEY_2");
        assert_eq!(holder("2fa", &[]), "_2FA");
        assert_eq!(holder("khóa", &[]), "KH_A");
        assert_eq!(holder("user", &[]), "MY_USER");
        assert_eq!(holder("Path", &[]), "MY_PATH");
    }

    #[test]
    fn a_long_command_breaks_into_lines() {
        let mut line = Line::new("s1post run");
        line.value("a b");
        line.flag("--tag", "-x");
        assert_eq!(
            Line {
                start: line.start.clone(),
                parts: line.parts.clone()
            }
            .finish(),
            "s1post run 'a b' --tag=-x"
        );
        line.flag("-e", &"x".repeat(90));
        assert!(
            line.finish()
                .starts_with("s1post run 'a b' \\\n  --tag=-x \\\n  -e x")
        );
    }
}
