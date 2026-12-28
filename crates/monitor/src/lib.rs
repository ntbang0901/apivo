//! Computes when a schedule runs, and keeps the machine awake while it does.
//!
//! This crate knows nothing about the app: it reads no files, makes no network calls, and the caller
//! always supplies the current time. All instants are milliseconds since 1970.

mod awake;
mod fields;
mod schedule;

pub use awake::{Awake, keep_awake, keep_responsive};
pub use schedule::{MOST_SLOTS, Schedule, ScheduleError, Slots, local_timezone};
