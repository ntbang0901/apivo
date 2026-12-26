use s1post_store::new_id;

/// Vì sao một chỗ trong code không có giá trị thật.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Why {
    Secret,
    /// Người dùng muốn giữ nguyên biến.
    Kept,
    Missing,
    /// Giá trị nhạy cảm gõ thẳng, không có tên để hiện.
    Masked,
}

struct Mark {
    code: String,
    shown: String,
    why: Why,
    used: bool,
}

/// Mã tạm đứng thay cho giá trị trong lúc engine dựng request.
///
/// Mã chỉ có chữ thường, nên đi qua URL, tên máy chủ, JSON hay form đều không đổi.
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

    /// Mã của biến `name`. Gọi lại với cùng tên thì vẫn là mã cũ.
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

    /// Có giá trị bị giấu trong `text`, chứ không phải chỉ thiếu.
    pub fn hides_in(&self, text: &str) -> bool {
        let hidden = |mark: &&Mark| matches!(mark.why, Why::Secret | Why::Masked);
        let mut hidden = self.list.iter().filter(hidden);
        hidden.any(|mark| text.contains(&mark.code))
    }

    /// Đổi mã thành chữ hiện cho người dùng, và nhớ lại là chỗ đó có dùng.
    pub fn restore(&mut self, text: &str) -> String {
        let mut text = text.to_owned();
        // Tên của biến lồng nhau chứa mã của biến bên trong, và biến bên trong được đánh dấu trước.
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

    /// Tên các biến có trong code vì lý do `why`.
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

/// Bốn chữ cho mỗi số, để không mã nào là phần đầu của mã khác.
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
