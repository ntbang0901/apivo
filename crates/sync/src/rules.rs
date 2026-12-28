//! Switches that turn off one rule at a time, for tests only, and counters of what one merge did.

#[cfg(feature = "broken-rules")]
thread_local! {
    static BROKEN: std::cell::Cell<Option<&'static str>> = const { std::cell::Cell::new(None) };
}

/// Turns off one rule on this thread, so a test can prove the rule is watched.
#[cfg(feature = "broken-rules")]
pub fn break_rule(rule: Option<&'static str>) {
    BROKEN.set(rule);
}

#[cfg(feature = "broken-rules")]
pub(crate) fn broken(rule: &str) -> bool {
    BROKEN.get() == Some(rule)
}

#[cfg(not(feature = "broken-rules"))]
pub(crate) const fn broken(_: &str) -> bool {
    false
}

#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct Notes {
    /// Clashes that had to be asked about.
    pub questions: usize,
    /// Things brought back because the other side still needed them.
    pub revived: usize,
    /// Moves on this machine that could not be kept.
    pub place_lost: usize,
    pub merged_quietly: usize,
    pub put_aside: usize,
    pub undone: usize,
}
