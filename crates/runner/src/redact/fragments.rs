//! Finds pieces cut out of a known secret.
//!
//! Comparison libraries shorten long strings, JSON errors quote only around the fault, and scripts often
//! print the first few characters. Such a piece does not match the whole value yet leaks most of it.

use std::{collections::HashMap, ops::Range};

use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

use super::fields::jumps;

/// Shorter pieces do not count: they match too much ordinary text.
const SHORTEST: usize = 8;

/// Indexing every `GRAM`-byte slice of a secret means text only needs checking every `STEP` bytes: any
/// common run of [`SHORTEST`] bytes holds a whole slice starting at such a position.
const GRAM: usize = 5;
const STEP: usize = SHORTEST + 1 - GRAM;

/// A prefix shared by many tokens (`eyJhbGci`) need not be checked fully; they have other slices.
const MOST_HOLDERS: usize = 32;

/// More guessed-by-name tokens than this is server data rather than credentials.
const MOST_GUESSED_GRAMS: usize = 200_000;

/// The longest common key is a PEM private key, about 3 KB.
const LONGEST: usize = 8 * 1024;

const SIEVE_BITS: u32 = 20;

#[derive(Clone, Debug, Default)]
pub(super) struct Fragments {
    secrets: Vec<Secret>,
    /// A slice, with the secrets containing it and where.
    grams: HashMap<[u8; GRAM], Vec<(usize, usize)>>,
    /// Rules out almost every position of a large body without using the table above.
    sieve: Vec<u64>,
    guessed: usize,
}

#[derive(Clone, Debug)]
struct Secret {
    text: String,
    /// A sentence such as "token must not be empty" may also sit in a field named `token`. Its pieces are
    /// ordinary words.
    may_be_prose: bool,
}

/// A run shared by the examined text and a secret.
struct Common<'a> {
    secret: &'a Secret,
    /// Where the run is inside the secret.
    from: usize,
    range: Range<usize>,
}

impl Fragments {
    /// `is_sure`: the user said it is secret, not a guess from the field name.
    pub fn add(&mut self, secret: &str, is_sure: bool) {
        for piece in pieces(secret) {
            self.add_piece(piece, is_sure, false);
            let percent = utf8_percent_encode(piece, NON_ALPHANUMERIC).to_string();
            if piece.is_ascii() && percent != piece {
                self.add_piece(&percent, is_sure, true);
            }
        }
    }

    fn add_piece(&mut self, text: &str, is_sure: bool, is_encoded: bool) {
        let text = &text[..text.floor_char_boundary(LONGEST)];
        let is_full = !is_sure && self.guessed >= MOST_GUESSED_GRAMS;
        if text.len() <= SHORTEST || is_full {
            return;
        }
        self.sieve.resize(1 << (SIEVE_BITS - 6), 0);
        let holder = self.secrets.len();
        for (at, gram) in text.as_bytes().windows(GRAM).enumerate() {
            let Ok(gram) = <[u8; GRAM]>::try_from(gram) else {
                continue;
            };
            // Without "%" the unencoded form already covers it. The rest is the dashes of a PEM key.
            if is_encoded && !gram.contains(&b'%') || gram.iter().all(|byte| *byte == gram[0]) {
                continue;
            }
            let (word, bit) = sieve_place(gram);
            self.sieve[word] |= bit;
            let holders = self.grams.entry(gram).or_default();
            if holders.len() < MOST_HOLDERS {
                holders.push((holder, at));
            }
            self.guessed += usize::from(!is_sure);
        }
        self.secrets.push(Secret {
            text: text.to_owned(),
            may_be_prose: !is_sure && text.contains(char::is_whitespace),
        });
    }

    /// `known` are the ranges already to be masked, in order.
    pub fn find(&self, text: &str, known: &[Range<usize>]) -> Vec<Range<usize>> {
        let mut found = vec![];
        if self.secrets.is_empty() {
            return found;
        }
        let bytes = text.as_bytes();
        let mut known = known.iter().peekable();
        // Rejected runs not yet read past. Measuring again at each of their slices would be quadratic in
        // their length.
        let mut rejected: Vec<((usize, usize), usize)> = vec![];
        let mut at = 0;
        while let Some(gram) = bytes.get(at..).and_then(|rest| rest.first_chunk::<GRAM>()) {
            let (word, bit) = sieve_place(*gram);
            if self.sieve[word] & bit == 0 {
                at += STEP;
                continue;
            }
            while known.next_if(|range| range.end <= at).is_some() {}
            if let Some(range) = known.peek().filter(|range| range.start <= at) {
                at = range.end;
                continue;
            }
            rejected.retain(|(_, end)| *end > at);
            let mut longest = 0..0;
            for &(holder, from) in self.grams.get(gram).into_iter().flatten() {
                // Same secret and same offset means the same run.
                let shift = (holder, at.wrapping_sub(from));
                if rejected.iter().any(|(known, _)| *known == shift) {
                    continue;
                }
                let common = self.common(holder, from, text, at);
                if !common.tells(text) {
                    rejected.push((shift, common.range.end));
                } else if common.range.len() > longest.len() {
                    longest = common.range;
                }
            }
            if longest.is_empty() {
                at += STEP;
            } else {
                at = longest.end;
                found.push(longest);
            }
        }
        found
    }

    /// The longest common run containing this slice.
    fn common(&self, holder: usize, from: usize, text: &str, at: usize) -> Common<'_> {
        let secret = &self.secrets[holder];
        let (all, own) = (text.as_bytes(), secret.text.as_bytes());
        let is_same = |(a, b): &(&u8, &u8)| a == b;
        let before = all[..at].iter().rev().zip(own[..from].iter().rev());
        let after = all[at..].iter().zip(&own[from..]);
        let start = at - before.take_while(is_same).count();
        let end = at + after.take_while(is_same).count();
        let start = text.ceil_char_boundary(start);
        Common {
            secret,
            from: from + start - at,
            range: start..text.floor_char_boundary(end).max(start),
        }
    }
}

impl Common<'_> {
    /// Whether this run really is a piece of the secret, or just a common word such as "production"
    /// inside `production-key-1`.
    fn tells(&self, text: &str) -> bool {
        let shown = &text[self.range.clone()];
        let length = shown.chars().count();
        if length < SHORTEST || self.is_in_another_value(text) {
            return false;
        }
        let jumps = jumps(shown);
        if jumps * 4 >= length {
            return true;
        }
        let is_cut =
            text[self.range.end..].starts_with('…') || text[..self.range.start].ends_with('…');
        if is_cut && (jumps > 0 || length >= 12) {
            return true;
        }
        let has_digit = shown.contains(|c: char| c.is_ascii_digit());
        if has_digit && shown.len() * 4 >= self.secret.text.len() * 3 {
            return true;
        }
        length >= 16 && !self.secret.may_be_prose && has_variety(shown)
    }

    /// Time-based codes, dates or emails on one domain share long runs. A piece cut from a secret ends at
    /// the cut on at least one side, whereas here the text goes on and differs from the secret.
    fn is_in_another_value(&self, text: &str) -> bool {
        let (before, rest) = self.secret.text.split_at(self.from);
        let after = &rest[self.range.len()..];
        let goes_on = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
        let starts_apart = goes_on(before.chars().next_back())
            && goes_on(text[..self.range.start].chars().next_back());
        let ends_apart =
            goes_on(after.chars().next()) && goes_on(text[self.range.end..].chars().next());
        starts_apart && (ends_apart || after.is_empty()) || ends_apart && before.is_empty()
    }
}

fn sieve_place(gram: [u8; GRAM]) -> (usize, u64) {
    let [a, b, c, d, e] = gram.map(u64::from);
    let key = a | b << 8 | c << 16 | d << 24 | e << 32;
    let hash = key.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> (64 - SIEVE_BITS);
    ((hash >> 6) as usize, 1 << (hash & 63))
}

/// A run of dashes or zeros says nothing.
fn has_variety(text: &str) -> bool {
    let mut seen = vec![];
    text.chars().any(|c| {
        if !seen.contains(&c) {
            seen.push(c);
        }
        seen.len() >= 6
    })
}

/// When a secret is a URL only the parts that can hold a key are worth remembering. The host name is in
/// every other URL.
fn pieces(secret: &str) -> Vec<&str> {
    let Some((_, rest)) = secret.split_once("://").filter(|(scheme, _)| {
        scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    }) else {
        return vec![secret];
    };
    let (authority, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    let login = authority.rsplit_once('@').map_or("", |(login, _)| login);
    let login = login.split(':');
    login.chain(path.split(['/', '?', '&', '=', '#'])).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found<'a>(secrets: &[(&str, bool)], text: &'a str) -> Vec<&'a str> {
        let mut fragments = Fragments::default();
        for (secret, is_sure) in secrets {
            fragments.add(secret, *is_sure);
        }
        let ranges = fragments.find(text, &[]);
        ranges.into_iter().map(|range| &text[range]).collect()
    }

    const KEY: &str = "sk-Zx1Cv2Bn3Mq4We5Rt6Yu7Io8Pa9Sd0Fg1Hj2Kl3";

    #[test]
    fn a_piece_is_found_wherever_it_was_cut() {
        for from in 0..KEY.len() - 12 {
            for to in from + 12..=KEY.len() {
                let piece = &KEY[from..to];
                let text = format!("lỗi '{piece}…' ở đây");
                assert_eq!(found(&[(KEY, false)], &text), [piece]);
                assert_eq!(found(&[(KEY, false)], piece), [piece]);
            }
        }
    }

    #[test]
    fn a_piece_of_any_kind_of_key_is_found() {
        for (secret, piece) in [
            ("550e8400-e29b-41d4-a716-446655440000", "e29b-41d4-a716"),
            ("9f86d081884c7d659a2feaa0c55ad015a3bf4f1b", "84c7d659a2fe"),
            ("JBSWY3DPEHPK3PXPJBSWY3DPEHPK3PXP", "WY3DPEHPK3PX"),
            ("4111222233334444", "111222233334444"),
            ("ngựa-đúng-pin-kẹp-giấy", "úng-pin-kẹp-giấy"),
            ("con ngựa đúng pin kẹp giấy", "ngựa đúng pin kẹp"),
            ("https://hooks.test/T0/Zx1Cv2Bn3Mq4We5", "1Cv2Bn3Mq4W"),
            ("postgres://an:Zx1Cv2Bn3Mq4@db.test/app", "x1Cv2Bn3Mq"),
            ("Zx1+Cv2/Bn3=Mq4/We5", "v2%2FBn3%3DMq4"),
        ] {
            assert_eq!(found(&[(secret, true)], &format!("<{piece}>")), [piece]);
        }
    }

    #[test]
    fn ordinary_text_is_left_alone() {
        for (secret, text) in [
            (KEY, "sk-Zx1C sk- 2Kl3"),
            ("production-key-2024", "production key-2024 production…"),
            ("password12", "sai password rồi, password…"),
            ("nguyenvana2024", "nguyenvana@example.com"),
            (
                "https://db1.example.com:5432/v1/customers",
                "https://db1.example.com:5432/v1/orders customers",
            ),
            (
                "-----BEGIN CERTIFICATE-----",
                "--------------------------------",
            ),
            ("GA1.2.1700000000", "1700000001 GA1.2.3"),
        ] {
            assert_eq!(found(&[(secret, true)], text), [""; 0], "{text}");
        }
        // Guessing from the field name sometimes takes a whole sentence.
        let prose = [("The token field is required.", false)];
        assert_eq!(found(&prose, "The user field is required."), [""; 0]);
    }

    #[test]
    fn a_similar_value_is_not_a_piece() {
        // Time-based codes and dates all start alike.
        for (secret, other) in [
            ("65a1b2c3d4e5f6a7b8c9d0e1", "65a1b2c3d4e5f6a7b8c9d0e2"),
            ("65a1b2c3d4e5f6a7b8c9d0e1", "65a1b2ffd4e5f6a7b8c9d0ff"),
            (
                "0190a1b2-c3d4-7e5f-8a6b-7c8d9e0f1a2b",
                "0190a1b2-c3d4-7000-9abc-def012345678",
            ),
            ("2024-12-26T10:00:00Z", "2024-12-26T10:00:07Z"),
            ("nguyen.an2024@example.com", "tran.an2024@example.com"),
        ] {
            assert_eq!(found(&[(secret, true)], &format!("mã {other}.")), [""; 0]);
        }
    }

    #[test]
    fn places_already_known_are_skipped() {
        let mut fragments = Fragments::default();
        fragments.add(KEY, true);
        let text = format!("{KEY} {}", &KEY[..20]);
        let known = 0..KEY.len();
        let rest = KEY.len() + 1..text.len();
        assert_eq!(fragments.find(&text, &[known]), [rest]);
    }
}
