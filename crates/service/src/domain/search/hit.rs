//! Một chỗ khớp dưới dạng giao diện cần để hiện và để mở.

use s1post_inspect::find::{Finder, Found};
use serde::Serialize;
use ts_rs::TS;

use super::places::{Piece, Place};

/// Đoạn chữ quanh chỗ khớp, tính theo ký tự.
const BEFORE: usize = 40;
const AFTER: usize = 120;
const LONGEST: usize = 200;
const CUT: char = '…';

#[derive(Clone, Serialize, TS)]
pub(super) struct SearchHit {
    pub place: Place,
    /// JSON pointer của ô trong tài liệu, ví dụ `/headers/0/value`.
    pub pointer: String,
    /// Tên của những thứ chứa ô này, ví dụ tên của ví dụ đã lưu rồi tên header.
    pub names: Vec<String>,
    /// Dòng trong ô, tính từ 1. `null` khi ô chỉ có một dòng.
    pub line: Option<u32>,
    /// Vị trí trong ô, tính theo đơn vị UTF-16 như chuỗi của JavaScript.
    pub from: u32,
    pub to: u32,
    pub before: String,
    pub text: String,
    pub after: String,
    /// Chữ sẽ nằm ở đây sau khi thay.
    pub next: Option<String>,
    /// Nằm trong ô bí mật: chỉ nói là có khớp, các đoạn chữ và vị trí đều trống.
    pub secret: bool,
}

/// Bộ đếm UTF-16 và dòng đi dần theo các chỗ khớp, để chữ dài có nhiều chỗ khớp không bị đếm lại
/// từ đầu.
#[derive(Default)]
pub(super) struct Ruler {
    byte: usize,
    units: usize,
    lines: usize,
}

impl Ruler {
    /// `byte` không được nhỏ hơn lần trước.
    pub fn units(&mut self, text: &str, byte: usize) -> u32 {
        let passed = &text[self.byte..byte];
        self.units += passed.chars().map(char::len_utf16).sum::<usize>();
        self.lines += passed.matches('\n').count();
        self.byte = byte;
        clamp(self.units)
    }

    fn line(&self) -> u32 {
        clamp(self.lines + 1)
    }
}

fn clamp(number: usize) -> u32 {
    u32::try_from(number).unwrap_or(u32::MAX)
}

impl SearchHit {
    pub fn new(
        piece: &Piece<'_>,
        found: &Found,
        ruler: &mut Ruler,
        finder: &Finder,
        with: Option<&str>,
    ) -> Self {
        let text: &str = &piece.text;
        let hit = Self::blank(piece);
        let from = ruler.units(text, found.range.start);
        let line = text.contains('\n').then(|| ruler.line());
        let to = ruler.units(text, found.range.end);
        if piece.secret {
            return hit;
        }
        let matched = &text[found.range.clone()];
        let head = &text[..found.range.start];
        let head = head.rsplit('\n').next().unwrap_or(head);
        let tail = &text[found.range.end..];
        let is_one_line = !matched.contains('\n');
        let tail = tail.lines().next().filter(|_| is_one_line).unwrap_or("");
        Self {
            line,
            from,
            to,
            before: last(head.trim_start()),
            text: first(matched, LONGEST),
            after: first(tail, AFTER),
            next: with.map(|with| first(&finder.replacement(text, found, with), LONGEST)),
            ..hit
        }
    }

    fn blank(piece: &Piece<'_>) -> Self {
        let names = piece.names.iter().filter(|name| !name.is_empty());
        Self {
            place: piece.place,
            pointer: piece.at.pointer(),
            names: names.map(|name| first(name, LONGEST)).collect(),
            line: None,
            from: 0,
            to: 0,
            before: String::new(),
            text: String::new(),
            after: String::new(),
            next: None,
            secret: piece.secret,
        }
    }
}

/// Phần đầu của dòng đầu tiên.
fn first(text: &str, longest: usize) -> String {
    let line = text.split(['\n', '\r']).next().unwrap_or(text);
    match line.char_indices().nth(longest) {
        Some((end, _)) => format!("{}{CUT}", &line[..end]),
        None if line.len() < text.len() => format!("{line}{CUT}"),
        None => line.to_owned(),
    }
}

/// Phần cuối, vì chỗ khớp đứng ngay sau nó.
fn last(text: &str) -> String {
    match text.char_indices().rev().nth(BEFORE) {
        Some((start, c)) => format!("{CUT}{}", &text[start + c.len_utf8()..]),
        None => text.to_owned(),
    }
}
