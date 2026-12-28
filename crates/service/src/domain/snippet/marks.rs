use s1post_store::new_id;

/// Why a place in the code has no real value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Why {
    Secret,
    /// The user wants the variable kept.
    Kept,
    Missing,
    /// A typed sensitive value with no name to show.
    Masked,
}

struct Mark {
    code: String,
    shown: String,
    why: Why,
    used: bool,
}

/// Placeholders standing for values while the engine builds the request.
///
/// They are lowercase letters only, so they survive URLs, host names, JSON and forms unchanged.
pub(super) struct Marks {
    prefix: String,
    list: Vec<Mark>,
}

impl Marks {
    pub fn new() -> Self {
        let letters = new_id()
            .bytes()
            .filter(u8::is_ascii_hexdigit)
            .take(16)
            .map(|byte| char::from(b'g' + byte % 16))
            .collect::<String>();
        Self {
            prefix: format!("zqx{letters}"),
            list: vec![],
        }
    }

    /// The placeholder of variable `name`. The same name gets the same one.
    pub fn variable(&mut self, name: &str, why: Why) -> String {
        self.add(format!("{{{{{name}}}}}"), why)
    }

    pub fn mask(&mut self) -> String {
        self.add(s1post_runner::MASK.to_owned(), Why::Masked)
    }

    fn add(&mut self, shown: String, why: Why) -> String {
        if let Some(mark) = self.list.iter_mut().find(|mark| mark.shown == shown) {
            mark.why = why;
            return mark.code.clone();
        }
        let code = format!("{}{}", self.prefix, letters(self.list.len()));
        self.list.push(Mark {
            code: code.clone(),
            shown,
            why,
            used: false,
        });
        code
    }

    pub fn is_in(&self, text: &str) -> bool {
        text.contains(&self.prefix)
    }

    /// A value in `text` is hidden, not merely missing.
    pub fn hides_in(&self, text: &str) -> bool {
        let hidden = |mark: &&Mark| matches!(mark.why, Why::Secret | Why::Masked);
        let mut hidden = self.list.iter().filter(hidden);
        hidden.any(|mark| text.contains(&mark.code))
    }

    /// Turns placeholders into shown text, remembering the place used it.
    pub fn restore(&mut self, text: &str) -> String {
        let mut text = text.to_owned();
        // A nested variable's name holds the inner placeholder, and the inner is marked first.
        for mark in self.list.iter_mut().rev() {
            if text.contains(&mark.code) {
                mark.used = true;
                text = text.replace(&mark.code, &mark.shown);
            }
        }
        text
    }

    pub fn is_used(&self, why: Why) -> bool {
        self.list.iter().any(|mark| mark.used && mark.why == why)
    }

    /// Names of variables in the code for reason `why`.
    pub fn used(&self, why: Why) -> Vec<String> {
        let used = self.list.iter().filter(|mark| mark.used && mark.why == why);
        used.map(|mark| {
            let shown = self.shown(&mark.shown);
            shown
                .trim_start_matches("{{")
                .strip_suffix("}}")
                .unwrap_or_default()
                .to_owned()
        })
        .collect()
    }

    fn shown(&self, text: &str) -> String {
        let marks = self.list.iter().rev();
        marks.fold(text.to_owned(), |text, mark| {
            text.replace(&mark.code, &mark.shown)
        })
    }
}

/// Four letters per number, so no placeholder prefixes another.
fn letters(mut number: usize) -> String {
    let mut out = String::new();
    for _ in 0..4 {
        out.push(char::from(b'a' + (number % 26) as u8));
        number /= 26;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restores_every_mark_and_remembers_which_were_used() {
        let mut marks = Marks::new();
        let token = marks.variable("token", Why::Secret);
        let shop = marks.variable("cửa hàng", Why::Missing);
        marks.variable("thừa", Why::Missing);
        assert_eq!(marks.variable("token", Why::Secret), token);
        assert!(marks.is_in(&token) && marks.hides_in(&token) && !marks.hides_in(&shop));
        let text = marks.restore(&format!("a{token}b{shop}{token}"));
        assert_eq!(text, "a{{token}}b{{cửa hàng}}{{token}}");
        assert_eq!(marks.used(Why::Secret), ["token"]);
        assert_eq!(marks.used(Why::Missing), ["cửa hàng"]);
    }

    #[test]
    fn a_nested_name_comes_back_whole() {
        let mut marks = Marks::new();
        let inner = marks.variable("vùng", Why::Missing);
        let outer = marks.variable(&format!("url_{inner}"), Why::Missing);
        assert_eq!(marks.restore(&outer), "{{url_{{vùng}}}}");
        assert_eq!(marks.used(Why::Missing), ["vùng", "url_{{vùng}}"]);
    }
}
