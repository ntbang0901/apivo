//! Built-in dynamic variables: `{{$guid}}`, `{{$timestamp}}`, `{{$randomEmail}}`…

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

/// One dynamic variable, for suggestions while typing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dynamic {
    /// Includes the `$`.
    pub name: &'static str,
    /// A short English description.
    pub about: &'static str,
}

/// Every dynamic variable, in groups.
pub fn all() -> &'static [Dynamic] {
    table::ALL
}
