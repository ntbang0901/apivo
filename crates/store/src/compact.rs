//! Two ways of writing the same type: every field for the interface, and compact for files.
//!
//! The interface needs every field so it does not have to guess defaults. A file is the opposite:
//! only what differs from the default is written, so neither a reader nor Git sees redundant lines.

use std::cell::Cell;

use serde::Serialize;
use serde_json::Value;

thread_local! {
    static COMPACT: Cell<bool> = const { Cell::new(false) };
}

/// Turns compact mode on while writing. Restores the previous mode when dropped, even if the
/// writing function panics.
struct Guard(bool);

impl Guard {
    fn on() -> Self {
        Self(COMPACT.replace(true))
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        COMPACT.set(self.0);
    }
}

pub(crate) fn to_value<T: Serialize>(value: &T) -> Result<Value, serde_json::Error> {
    let _guard = Guard::on();
    serde_json::to_value(value)
}

fn compact() -> bool {
    COMPACT.get()
}

/// Currently writing in compact form, for types that know their own defaults.
pub(crate) fn is_on() -> bool {
    compact()
}

pub(crate) fn blank(text: &str) -> bool {
    compact() && text.is_empty()
}

pub(crate) fn none<T>(value: &Option<T>) -> bool {
    compact() && value.is_none()
}

pub(crate) fn no_items<T>(list: &[T]) -> bool {
    compact() && list.is_empty()
}

pub(crate) fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    compact() && *value == T::default()
}

pub(crate) fn on(value: &bool) -> bool {
    compact() && *value
}

pub(crate) fn off(value: &bool) -> bool {
    compact() && !*value
}
