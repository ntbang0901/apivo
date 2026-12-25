use std::{borrow::Cow, ops::Range};

use super::Found;

/// Những khác biệt được giữ lại khi so hai đoạn chữ.
#[derive(Clone, Copy, Debug)]
pub(super) struct Fold {
    pub case: bool,
    pub marks: bool,
}

impl Fold {
    /// Đưa chữ về dạng dùng để so.
    pub fn apply(self, text: &str) -> Cow<'_, str> {
        if self.case && (self.marks || text.is_ascii()) {
            return Cow::Borrowed(text);
        }
        if text.is_ascii() {
            // Phần lớn chữ trong request là ASCII viết thường sẵn, khỏi chép lại.
            return if text.bytes().any(|byte| byte.is_ascii_uppercase()) {
                Cow::Owned(text.to_ascii_lowercase())
            } else {
                Cow::Borrowed(text)
            };
        }
        let mut out = String::with_capacity(text.len());
        for c in text.chars() {
            self.each(c, |c| out.push(c));
        }
        Cow::Owned(out)
    }

    pub fn each(self, c: char, mut push: impl FnMut(char)) {
        if !self.marks && is_mark(c) {
            return;
        }
        let bare = |c: char| if self.marks { c } else { without_mark(c) };
        if self.case {
            push(bare(c));
        } else if c.is_ascii() {
            push(c.to_ascii_lowercase());
        } else {
            for c in c.to_lowercase() {
                // "İ" viết thường thành "i" kèm một dấu rời.
                if self.marks || !is_mark(c) {
                    push(bare(c));
                }
            }
        }
    }
}

/// Dấu rời đứng sau chữ cái, cách viết mà một số bộ gõ và macOS dùng.
fn is_mark(c: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&c)
}

fn without_mark(c: char) -> char {
    if c.is_ascii() {
        return c;
    }
    let lower = c.to_lowercase().next().unwrap_or(c);
    let base = match lower {
        'à'..='å' | 'ā' | 'ă' | 'ą' | 'ạ'..='ặ' => 'a',
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => 'c',
        'ď' | 'đ' => 'd',
        'è'..='ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' | 'ẹ'..='ệ' => 'e',
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => 'g',
        'ì'..='ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ỉ'..='ị' => 'i',
        'ñ' | 'ń' | 'ņ' | 'ň' => 'n',
        'ò'..='ö' | 'ø' | 'ō' | 'ŏ' | 'ő' | 'ơ' | 'ọ'..='ợ' => 'o',
        'ŕ' | 'ŗ' | 'ř' => 'r',
        'ś' | 'ŝ' | 'ş' | 'š' => 's',
        'ţ' | 'ť' => 't',
        'ù'..='ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' | 'ư' | 'ụ'..='ự' => 'u',
        'ý' | 'ÿ' | 'ỳ'..='ỹ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        _ => return c,
    };
    if lower == c {
        base
    } else {
        base.to_ascii_uppercase()
    }
}

/// Bản đồ từ chữ đã gấp về chữ gốc. Chỉ dựng khi có chỗ khớp.
pub(super) struct Folded {
    /// Với mỗi ký tự gốc còn lại sau khi gấp: vị trí trong chữ đã gấp và trong chữ gốc.
    chars: Vec<(usize, usize)>,
    len: usize,
}

impl Folded {
    pub fn new(text: &str, fold: Fold) -> Self {
        let mut chars = vec![];
        let mut at = 0;
        for (origin, c) in text.char_indices() {
            let start = at;
            fold.each(c, |c| at += c.len_utf8());
            if at > start {
                chars.push((start, origin));
            }
        }
        Self {
            chars,
            len: text.len(),
        }
    }

    pub fn restore(&self, found: Vec<Found>) -> Vec<Found> {
        found
            .into_iter()
            .map(|found| Found {
                range: self.origin(&found.range),
                groups: found
                    .groups
                    .into_iter()
                    .map(|group| group.map(|range| self.origin(&range)))
                    .collect(),
            })
            .collect()
    }

    fn origin(&self, range: &Range<usize>) -> Range<usize> {
        let holding = |at: usize| self.chars.partition_point(|(folded, _)| *folded <= at);
        let origin = |index: usize| {
            self.chars
                .get(index)
                .map_or(self.len, |(_, origin)| *origin)
        };
        let start = match holding(range.start) {
            0 => 0,
            index => origin(index - 1),
        };
        if range.is_empty() {
            return start..start;
        }
        // Dấu rời đứng sau chữ cuối cùng thuộc về chữ đó.
        start..origin(holding(range.end - 1))
    }
}
