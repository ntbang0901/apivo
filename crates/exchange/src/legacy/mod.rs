//! Phần chung khi đưa bộ test của công cụ khác sang: biến, bí mật và script `pm`.

pub mod address;
pub mod paths;
#[cfg(test)]
pub(crate) mod run_tests;
pub mod script;
pub mod secrets;
pub mod variables;
