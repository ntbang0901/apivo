//! Biến động dựng sẵn: `{{$guid}}`, `{{$timestamp}}`, `{{$randomEmail}}`…

mod dice;
pub mod expression;
mod files;
mod money;
mod net;
mod people;
mod table;
mod text;
mod time;
mod words;

pub use dice::Dice;
pub use table::{generate, generate_with};
pub use time::{iso_timestamp, local_zone, zone_name};

/// Một biến động, dùng cho gợi ý khi gõ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dynamic {
    /// Gồm cả dấu `$`.
    pub name: &'static str,
    /// Mô tả tiếng Việt, một câu ngắn.
    pub about: &'static str,
}

/// Mọi biến động, xếp theo nhóm.
pub fn all() -> &'static [Dynamic] {
    table::ALL
}
