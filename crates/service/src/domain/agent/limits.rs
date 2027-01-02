//! What a turn started from one of the app's own buttons may do. The app counts, so an agent that
//! keeps trying is stopped whatever it was told. Only the app's tools are bound by this.

use std::sync::Mutex;

use apivo_agent::{policy::is_safe, tools};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::space::lock;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct TurnLimits {
    /// Requests the turn may send, counting those scripts send.
    pub sends: u32,
    /// The tools of the app it may call.
    pub tools: Vec<String>,
    /// Only methods that change nothing, even where another was allowed before.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    pub safe_only: bool,
}

impl TurnLimits {
    /// A name that is no tool would be a limit nobody can read.
    pub fn check(&self) -> Result<(), String> {
        let known = tools::all();
        let unknown = self
            .tools
            .iter()
            .find(|name| !known.iter().any(|tool| tool.name == *name));
        match unknown {
            Some(name) => Err(format!("there is no tool named {name}")),
            None => Ok(()),
        }
    }
}

/// The limits of the turn under way and what is left of them.
pub(crate) struct Allowance {
    limits: TurnLimits,
    used: Mutex<u32>,
}

impl Allowance {
    pub fn new(limits: TurnLimits) -> Self {
        Self {
            limits,
            used: Mutex::new(0),
        }
    }

    /// For work that must not reach a server, such as running scripts again.
    pub fn nothing() -> Self {
        Self::new(TurnLimits {
            sends: 0,
            tools: vec![],
            safe_only: false,
        })
    }

    /// Whether not even the steps of signing in may go out, since no request will follow them.
    pub fn is_silent(&self) -> bool {
        self.limits.sends == 0
    }

    pub fn lets_tool(&self, tool: &str) -> Result<(), String> {
        if self.limits.tools.iter().any(|one| one == tool) {
            return Ok(());
        }
        Err(format!(
            "This turn may not use {tool}. It may only use: {}. Tell the user if more is needed.",
            self.limits.tools.join(", ")
        ))
    }

    pub fn lets_method(&self, method: &str) -> Result<(), String> {
        if !self.limits.safe_only || is_safe(method) {
            return Ok(());
        }
        Err(format!(
            "This turn only reads: it may send GET, HEAD and OPTIONS requests, not {method}."
        ))
    }

    fn over(&self) -> String {
        format!(
            "This turn may send at most {} requests. Stop, and tell the user what you found and what to try next.",
            self.limits.sends
        )
    }

    /// Whether `count` more would still fit, before anyone is asked about them.
    pub fn fits(&self, count: u32) -> Result<(), String> {
        let used = *lock(&self.used);
        match used.saturating_add(count) <= self.limits.sends {
            true => Ok(()),
            false => Err(self.over()),
        }
    }

    /// Counts `count` sends, or none of them when they do not all fit.
    pub fn take(&self, count: u32) -> Result<(), String> {
        let mut used = lock(&self.used);
        let after = used.saturating_add(count);
        if after > self.limits.sends {
            return Err(self.over());
        }
        *used = after;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limits(sends: u32) -> Allowance {
        Allowance::new(TurnLimits {
            sends,
            tools: vec!["send_request".into()],
            safe_only: false,
        })
    }

    #[test]
    fn many_at_once_get_exactly_what_is_left() {
        let allowance = limits(6);
        let taken = std::thread::scope(|scope| {
            let all: Vec<_> = (0..20).map(|_| scope.spawn(|| allowance.take(1))).collect();
            all.into_iter()
                .filter_map(|one| one.join().ok()?.ok())
                .count()
        });
        assert_eq!(taken, 6);
        assert!(allowance.fits(1).is_err());
    }

    #[test]
    fn a_run_that_does_not_fit_takes_nothing() {
        let allowance = limits(3);
        assert!(allowance.take(4).is_err());
        assert!(allowance.take(3).is_ok());
    }
}
