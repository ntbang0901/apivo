//! What a script nobody has reviewed sees in place of secret values.

use std::fmt;

use apivo_core::{Scope, Scopes, Variable};

/// Stands where a secret value would. A variable a script writes with it keeps its real value.
pub const COVERED: &str = "•••";

/// Covers secret values before a script can read them. The script still changes the real variables.
pub trait Veil: fmt::Debug + Send + Sync {
    fn hide(&self, scope: &mut Scope);
    /// A variable the script may read but not change.
    fn keeps(&self, name: &str) -> bool;
}

pub(crate) fn covered(veil: &dyn Veil, scopes: &Scopes) -> Scopes {
    let mut shown = scopes.clone();
    for scope in [
        &mut shown.local,
        &mut shown.data,
        &mut shown.environment,
        &mut shown.collection,
        &mut shown.globals,
    ] {
        veil.hide(scope);
    }
    shown
}

pub(crate) fn carries_cover(variable: &Variable) -> bool {
    let value = &variable.value;
    match value.as_str() {
        Some(text) => text.contains(COVERED),
        None => value.to_string().contains(COVERED),
    }
}
