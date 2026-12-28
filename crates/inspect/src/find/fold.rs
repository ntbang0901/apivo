use std::{borrow::Cow, ops::Range};

use super::Found;

/// The differences kept when comparing two texts.
#[derive(Clone, Copy, Debug)]
pub(super) struct Fold {
    pub case: bool,
    pub marks: bool,
}

impl Fold {
    /// Turns text into the form used for comparing.
    pub fn apply(self, text: &str) -> Cow<'_, str> {
        if self.case && (text.is_ascii() || (self.marks && !text.contains(is_mark))) {
            return Cow::Borrowed(text);
        }
        if text.is_ascii() {
            // Most text in a request is already lowercase ASCII, no need to copy it.
            return if text.bytes().any(|byte| byte.is_ascii_uppercase()) {
                Cow::Owned(text.to_ascii_lowercase())
            } else {
                Cow::Borrowed(text)
            };
        }
        let mut out = String::with_capacity(text.len());
        for (_, c) in letters(text) {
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
                // "İ" lowercases to "i" followed by a combining mark.
                if self.marks || !is_mark(c) {
                    push(bare(c));
                }
            }
        }
    }
}

/// Each character with its position. A letter and the combining marks after it are joined, so "sách" typed
/// either way is the same word.
pub(super) fn letters(text: &str) -> impl Iterator<Item = (usize, char)> {
    let mut chars = text.char_indices().peekable();
    std::iter::from_fn(move || {
        let (at, mut c) = chars.next()?;
        while let Some(joined) = chars.peek().and_then(|(_, mark)| joined(c, *mark)) {
            c = joined;
            chars.next();
        }
        Some((at, c))
    })
}

/// One vowel per line: without a mark, then in the order of `TONES`.
const VOWELS: [&str; 12] = [
    "aàáảãạ",
    "ăằắẳẵặ",
    "âầấẩẫậ",
    "eèéẻẽẹ",
    "êềếểễệ",
    "iìíỉĩị",
    "oòóỏõọ",
    "ôồốổỗộ",
    "ơờớởỡợ",
    "uùúủũụ",
    "ưừứửữự",
    "yỳýỷỹỵ",
];
const TONES: [char; 5] = ['\u{300}', '\u{301}', '\u{309}', '\u{303}', '\u{323}'];
/// Marks that turn one vowel into another.
const SHAPES: [(char, &str); 3] = [
    ('\u{302}', "aâeêoô"),
    ('\u{306}', "aă"),
    ('\u{31b}', "oơuư"),
];

/// The letter after receiving one more combining mark, if Vietnamese has that letter.
fn joined(c: char, mark: char) -> Option<char> {
    if !is_mark(mark) {
        return None;
    }
    let lower = c.to_lowercase().next()?;
    let (row, tone) = VOWELS
        .iter()
        .find_map(|row| Some((row, row.chars().position(|vowel| vowel == lower)?)))?;
    let new = if let Some(added) = TONES.iter().position(|one| *one == mark) {
        row.chars().nth(added + 1).filter(|_| tone == 0)?
    } else {
        let (_, pairs) = SHAPES.iter().find(|(shape, _)| *shape == mark)?;
        let base = row.chars().next()?;
        let pairs: Vec<char> = pairs.chars().collect();
        let shaped = pairs.chunks(2).find(|pair| pair[0] == base)?[1];
        let row = VOWELS.iter().find(|row| row.starts_with(shaped))?;
        row.chars().nth(tone)?
    };
    if lower == c {
        Some(new)
    } else {
        new.to_uppercase().next()
    }
}

/// Combining marks after a letter, the form some input methods and macOS use.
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

/// The map from folded text back to the original. Only built when there is a match.
pub(super) struct Folded {
    /// For each original character left after folding: its position in the folded and original text.
    chars: Vec<(usize, usize)>,
    len: usize,
}

impl Folded {
    pub fn new(text: &str, fold: Fold) -> Self {
        let mut chars = vec![];
        let mut at = 0;
        for (origin, c) in letters(text) {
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
        // Combining marks after the last character belong to it.
        start..origin(holding(range.end - 1))
    }
}
