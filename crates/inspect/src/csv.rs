//! Reads CSV and its relatives, separated by commas, semicolons, tabs or pipes.

use std::ops::Range;

/// One cell, as byte positions in the source, without the surrounding quotes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub range: Range<usize>,
    /// Contains doubled quotes.
    pub escaped: bool,
}

const SEPARATORS: [u8; 4] = [b',', b';', b'\t', b'|'];
/// Enough to guess the delimiter without reading the whole file.
const SAMPLE: usize = 20;

/// The delimiter giving the most and steadiest columns in the first rows.
pub fn separator(text: &str) -> u8 {
    let score = |separator: &u8| {
        let widths: Vec<usize> = rows(text, *separator)
            .take(SAMPLE)
            .map(|row| row.len())
            .collect();
        let first = widths.first().copied().unwrap_or(1);
        let same = widths.iter().filter(|width| **width == first).count();
        if first > 1 { same * 1000 + first } else { 0 }
    };
    // On a tie, the earlier delimiter wins.
    let best = SEPARATORS.iter().rev().max_by_key(|one| score(one));
    best.copied().unwrap_or(b',')
}

/// Every row, skipping blank lines. A misplaced quote is read as an ordinary character.
pub fn rows(text: &str, separator: u8) -> impl Iterator<Item = Vec<Field>> + '_ {
    let bytes = text.as_bytes();
    let mut at = 0;
    std::iter::from_fn(move || {
        while matches!(bytes.get(at), Some(b'\r' | b'\n')) {
            at += 1;
        }
        if at >= bytes.len() {
            return None;
        }
        let mut row = vec![];
        loop {
            let (field, next) = read(bytes, at, separator);
            row.push(field);
            at = next;
            if bytes.get(at) == Some(&separator) {
                at += 1;
            } else {
                return Some(row);
            }
        }
    })
}

fn read(bytes: &[u8], start: usize, separator: u8) -> (Field, usize) {
    let is_end = |byte: u8| byte == separator || byte == b'\n' || byte == b'\r';
    if bytes.get(start) == Some(&b'"') {
        let mut at = start + 1;
        let mut escaped = false;
        while let Some(byte) = bytes.get(at) {
            if *byte != b'"' {
                at += 1;
            } else if bytes.get(at + 1) == Some(&b'"') {
                escaped = true;
                at += 2;
            } else {
                break;
            }
        }
        let range = start + 1..at.min(bytes.len());
        let after = (at + 1).min(bytes.len());
        let tail = bytes[after..].iter().position(|byte| is_end(*byte));
        return (
            Field { range, escaped },
            tail.map_or(bytes.len(), |length| after + length),
        );
    }
    let length = bytes[start..].iter().position(|byte| is_end(*byte));
    let end = length.map_or(bytes.len(), |length| start + length);
    let range = start..end;
    (
        Field {
            range,
            escaped: false,
        },
        end,
    )
}
