use std::collections::{BTreeSet, HashMap};

use super::address::is_password;
use crate::looks_secret;

/// Ngắn hơn mức này thì một giá trị dễ trùng với chữ bình thường, nên chỉ thay đúng ô chứa nó.
const DISTINCT: usize = 8;

#[derive(Default)]
pub(super) struct Vault {
    /// Giá trị và biến giữ nó, dài đứng trước.
    known: Vec<(String, String)>,
    /// Những bí mật đủ riêng, xếp theo bốn byte đầu, dài đứng trước. File HAR lớn có hàng nghìn cookie và
    /// hàng nghìn body, tìm từng cookie trong từng body thì mất nhiều giây.
    starts: HashMap<[u8; 4], Vec<(String, String)>>,
    taken: BTreeSet<String>,
    /// Số kế tiếp để đặt tên `token2`, `token3`… theo từng gốc.
    numbers: HashMap<String, usize>,
    added: Vec<(String, String)>,
}

impl Vault {
    pub(super) fn reserve(&mut self, name: &str) {
        self.taken.insert(name.to_owned());
    }

    pub(super) fn learn(&mut self, value: &str, name: &str) {
        // Dài đứng trước: token nằm trong một token dài hơn mà thay trước thì phần đuôi còn lại trong file.
        let insert = |list: &mut Vec<(String, String)>| {
            let at = list.partition_point(|(known, _)| known.len() >= value.len());
            list.insert(at, (value.to_owned(), name.to_owned()));
        };
        insert(&mut self.known);
        if is_distinct(value)
            && let Some(start) = value.as_bytes().first_chunk()
        {
            insert(self.starts.entry(*start).or_default());
        }
    }

    pub(super) fn into_added(self) -> Vec<(String, String)> {
        self.added
    }

    /// Tên biến giữ `value`, đặt biến mới theo `wanted` khi chưa có. `None` khi ô trống hoặc đã là
    /// `{{biến}}`.
    pub(super) fn name_for(&mut self, value: &str, wanted: &str) -> Option<String> {
        if value.trim().is_empty() || value.contains("{{") {
            return None;
        }
        let found = self.known.iter().find(|(known, _)| known == value);
        Some(match found {
            Some((_, name)) => name.clone(),
            None => {
                let name = self.free(wanted);
                self.learn(value, &name);
                self.added.push((name.clone(), value.to_owned()));
                name
            }
        })
    }

    /// Chữ đứng thay `value`.
    pub(super) fn keep(&mut self, value: &str, wanted: &str) -> Option<String> {
        self.name_for(value, wanted)
            .map(|name| format!("{{{{{name}}}}}"))
    }

    fn free(&mut self, wanted: &str) -> String {
        let mut name = wanted.to_owned();
        let number = self.numbers.entry(name.clone()).or_insert(2);
        while self.taken.contains(&name) {
            name = format!("{wanted}{number}");
            *number += 1;
        }
        self.taken.insert(name.clone());
        name
    }

    pub(super) fn replace(&mut self, value: &mut String, name: &str) {
        if let Some(new) = self.keep(value, name) {
            *value = new;
        }
    }

    pub(super) fn distinct(&self) -> impl Iterator<Item = (&str, &str)> {
        self.known
            .iter()
            .filter(|(value, _)| is_distinct(value))
            .map(|(value, name)| (value.as_str(), name.as_str()))
    }

    /// Thay mọi chỗ còn lại đang chép nguyên một bí mật đã biết.
    pub(super) fn scrub(&self, text: &mut String) {
        if self.starts.is_empty() {
            return;
        }
        let bytes = text.as_bytes();
        let mut out = String::new();
        let (mut copied, mut at) = (0, 0);
        while let Some(start) = bytes.get(at..).and_then(|rest| rest.first_chunk()) {
            let known = self.starts.get(start).and_then(|list| {
                list.iter()
                    .find(|(value, _)| bytes[at..].starts_with(value.as_bytes()))
            });
            match known {
                Some((value, name)) => {
                    out.push_str(&text[copied..at]);
                    out.push_str(&format!("{{{{{name}}}}}"));
                    at += value.len();
                    copied = at;
                }
                None => at += 1,
            }
        }
        if copied > 0 {
            out.push_str(&text[copied..]);
            *text = out;
        }
    }
}

/// Đủ riêng để thay ở bất cứ đâu gặp lại. Một từ thường như `password` thì không, kẻo thay cả tên ô và
/// đường dẫn.
fn is_distinct(value: &str) -> bool {
    let is_word = value.len() < 2 * DISTINCT && value.chars().all(|c| c.is_ascii_alphabetic());
    value.len() >= DISTINCT && !is_word
}

/// Giá trị viết sẵn đứng cạnh một tên nghe như bí mật có đáng giấu không. Mật khẩu thì ngắn vẫn là mật
/// khẩu; còn `token_type: "Bearer"` thì không phải bí mật.
pub(super) fn worth_hiding(name: &str, value: &str) -> bool {
    let is_password = is_password(name);
    // `tokenKey = "access_token"` ghi tên của một chỗ chứa, không phải giá trị. Dưới tên của mật khẩu
    // thì `my-secret-pass` vẫn là mật khẩu.
    let names_a_slot =
        !is_password && looks_secret(value, "") && !value.contains(|c: char| c.is_ascii_digit());
    !value.is_empty()
        && !value.contains("{{")
        && (value.len() >= DISTINCT || is_password && value.len() >= 4)
        && !names_a_slot
        && !value.eq_ignore_ascii_case(name)
}
