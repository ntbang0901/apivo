//! What a browser sign-in holds in memory between its steps. Nothing here reaches the disk: a
//! restart only means signing in again.

use std::{
    collections::HashMap,
    sync::{Mutex, PoisonError},
};

use crate::{account::login::Found, account::token_hash, door::error::Trouble, random};

/// How long the app has to trade the code for a session.
const CODE_LIFE: i64 = 60_000;
/// How long the person has to type the two-factor code.
const STEP_LIFE: i64 = 5 * 60_000;
const KEPT: usize = 1000;

/// What the app asked for when it opened the page.
#[derive(Clone, Debug)]
pub struct Asked {
    /// Where the browser goes back to, on the person's own machine.
    pub back: String,
    pub challenge: String,
    pub state: String,
    /// `app` or `cli`.
    pub client: &'static str,
    pub name: String,
    pub stay: bool,
}

/// Waiting for the two-factor code.
#[derive(Clone)]
pub struct Step {
    pub person: Found,
    pub login: String,
    pub asked: Asked,
}

struct Code {
    person: Found,
    asked: Asked,
    until: i64,
    used: bool,
    /// The session the first use made, to be taken back if the code shows up again.
    session: Option<String>,
    reused: bool,
}

#[derive(Default)]
struct Held {
    steps: HashMap<[u8; 32], (Step, i64)>,
    codes: HashMap<[u8; 32], Code>,
}

#[derive(Default)]
pub struct Pending(Mutex<Held>);

/// What a code presented to the server turns out to be.
pub enum Redeemed {
    First(Found, Asked),
    /// Used before: the session made then, if it exists by now, has to end.
    Again(Option<String>),
    Unknown,
}

impl Pending {
    fn held(&self) -> std::sync::MutexGuard<'_, Held> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A short-lived ticket standing for a password already checked.
    pub fn wait_for_code(&self, step: Step, now: i64) -> Result<String, Trouble> {
        let ticket = random::token("")?;
        let mut held = self.held();
        held.steps.retain(|_, (_, until)| *until > now);
        if held.steps.len() >= KEPT {
            return Err(Trouble::busy());
        }
        held.steps
            .insert(token_hash(&ticket), (step, now + STEP_LIFE));
        Ok(ticket)
    }

    pub fn step(&self, ticket: &str, now: i64) -> Option<Step> {
        let held = self.held();
        let (step, until) = held.steps.get(&token_hash(ticket))?;
        (*until > now).then(|| step.clone())
    }

    /// The code the browser carries back to the app.
    pub fn issue(
        &self,
        ticket: Option<&str>,
        person: Found,
        asked: Asked,
        now: i64,
    ) -> Result<String, Trouble> {
        let code = random::token("")?;
        let mut held = self.held();
        if let Some(ticket) = ticket {
            held.steps.remove(&token_hash(ticket));
        }
        held.codes.retain(|_, code| code.until > now);
        if held.codes.len() >= KEPT {
            return Err(Trouble::busy());
        }
        let kept = Code {
            person,
            asked,
            until: now + CODE_LIFE,
            used: false,
            session: None,
            reused: false,
        };
        held.codes.insert(token_hash(&code), kept);
        Ok(code)
    }

    /// Takes the code: it works once, whatever becomes of that one try.
    pub fn redeem(&self, code: &str, now: i64) -> Redeemed {
        let mut held = self.held();
        let Some(found) = held.codes.get_mut(&token_hash(code)) else {
            return Redeemed::Unknown;
        };
        if found.until <= now {
            return Redeemed::Unknown;
        }
        if found.used {
            found.reused = true;
            return Redeemed::Again(found.session.take());
        }
        found.used = true;
        Redeemed::First(found.person.clone(), found.asked.clone())
    }

    /// Notes the session the code made. `true` when the code was presented again meanwhile, so the
    /// session must end at once.
    pub fn made(&self, code: &str, session: &str) -> bool {
        let mut held = self.held();
        let Some(found) = held.codes.get_mut(&token_hash(code)) else {
            return false;
        };
        if !found.reused {
            found.session = Some(session.to_owned());
        }
        found.reused
    }
}
