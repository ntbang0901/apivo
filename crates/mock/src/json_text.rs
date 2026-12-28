//! Reads where each `{{...}}` sits in JSON text before substitution, when it cannot be read as JSON yet.

/// Rewrites every `{{...}}`. `change` receives it with both braces, and `true` when it sits between two quotes.
pub(crate) fn each_variable(text: &str, change: impl Fn(&str, bool) -> String) -> String {
    let mut out = String::with_capacity(text.len());
    let mut is_inside = false;
    let mut rest = text;
    while let Some(at) = rest.find(['"', '\\', '{']) {
        let (before, here) = rest.split_at(at);
        out.push_str(before);
        if let Some(length) = here
            .starts_with("{{")
            .then(|| here.find("}}"))
            .flatten()
            .map(|end| end + 2)
        {
            out.push_str(&change(&here[..length], is_inside));
            rest = &here[length..];
            continue;
        }
        let mut letters = here.chars();
        let first = letters.next();
        out.extend(first);
        match first {
            Some('"') => is_inside = !is_inside,
            Some('\\') if is_inside => out.extend(letters.next()),
            _ => {}
        }
        rest = letters.as_str();
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::each_variable;

    #[test]
    fn every_place_is_told_apart() {
        let shown = |text: &str| {
            each_variable(text, |name, inside| {
                format!("{}{name}", if inside { "in" } else { "out" })
            })
        };
        for (text, wanted) in [
            (
                r#"{"a": "{{x}}", "b": {{y}}}"#,
                r#"{"a": "in{{x}}", "b": out{{y}}}"#,
            ),
            (r#"{"a\"": {{x}}}"#, r#"{"a\"": out{{x}}}"#),
            (r#"["\\", {{x}}]"#, r#"["\\", out{{x}}]"#),
            (r#"{{$body "a"}} "ấ{{b}}"#, r#"out{{$body "a"}} "ấin{{b}}"#),
            ("{{chưa đóng", "{{chưa đóng"),
            ("{", "{"),
            ("\"\\", "\"\\"),
        ] {
            assert_eq!(shown(text), wanted);
        }
    }
}
