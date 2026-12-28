//! Composes commands for POSIX shells, which CI machines use.

/// Longer than this puts each flag on its own line.
const WIDTH: usize = 90;

/// Variables the shell and operating system predefine.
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
        // A value starting with "-" standing alone would be read as another flag.
        let joint = if value.starts_with('-') && name.starts_with("--") {
            "="
        } else {
            " "
        };
        self.parts.push(format!("{name}{joint}{}", quote(value)));
    }

    /// Sets a variable from environment variable `holder`, so the secret is not in the command.
    pub fn variable(&mut self, name: &str, holder: &str) {
        self.parts
            .push(format!("--env-var {}={}", quote(name), taken_from(holder)));
    }

    /// Answers also come from environment variables, never written in the command.
    pub fn answer(&mut self, name: &str, holder: &str) {
        self.parts
            // Joined with an equals sign, so a name starting with a dash is not read as another
            // flag.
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

/// If the environment variable is unset the shell names it and stops, rather than sending an empty
/// value.
fn taken_from(holder: &str) -> String {
    format!("\"${{{holder}:?}}\"")
}

/// The environment variable for this variable. Shells accept only ASCII letters, digits and "_".
pub(super) fn holder(name: &str, taken: &[(String, String)]) -> String {
    let letter = |letter: char| match letter.is_ascii_alphanumeric() {
        true => letter.to_ascii_uppercase(),
        false => '_',
    };
    let mut base: String = name.chars().map(letter).collect();
    if base.is_empty() || base.starts_with(|first: char| first.is_ascii_digit()) {
        base.insert(0, '_');
    }
    // Every machine has these, so the command would silently send the machine's value.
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
