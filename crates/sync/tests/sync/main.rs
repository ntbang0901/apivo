//! Several simulated machines working on one workspace, plus hand-written tests for the rules the
//! simulation hardly reaches.
//!
//! `S1POST_SIM=100000` for a long run. `S1POST_SIM_ONE=back:1803` replays one sequence.

mod beside;
mod big;
mod files;
mod hand;
mod mem;
mod server;
mod sim;
mod waiting;

use std::cell::Cell;

thread_local! {
    /// The rule the wrapper around the server is skipping on this thread.
    static BROKEN_SERVER: Cell<Option<&'static str>> = const { Cell::new(None) };
}

pub fn is_broken(rule: &str) -> bool {
    BROKEN_SERVER.get() == Some(rule)
}

/// Turns off one rule, of the client or of the server wrapper, on this thread.
pub fn break_rule(rule: Option<&'static str>) {
    s1post_sync::break_rule(rule);
    BROKEN_SERVER.set(rule);
}
