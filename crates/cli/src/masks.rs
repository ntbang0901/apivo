use std::{
    collections::HashSet,
    sync::{Arc, Mutex, PoisonError, RwLock},
};

use s1post_core::{Header, Scopes};
use s1post_model::Collection;
use s1post_runner::{Event, Listener, Redactor, Reveal, hops};
use serde_json::Value;

/// The secret masker shared by the terminal and every report.
///
/// Must hear events before the reports do, since each exchange can bring a new secret.
#[derive(Clone)]
pub struct Masks {
    redactor: Arc<RwLock<Redactor>>,
    /// Places that could not be masked and have not been reported to the user.
    gaps: Arc<Mutex<Gaps>>,
}

#[derive(Default)]
struct Gaps {
    told: HashSet<String>,
    waiting: Vec<String>,
}

impl Masks {
    pub fn new(redactor: Redactor) -> Self {
        Self {
            redactor: Arc::new(RwLock::new(redactor)),
            gaps: Arc::default(),
        }
    }

    /// Remembers what the collection uses to sign in. Call before [`Masks::learn`].
    pub fn learn_collection(&self, collection: &Collection) {
        self.change(|redactor| redactor.learn_collection(collection));
    }

    pub fn learn(&self, scopes: &Scopes) {
        self.change(|redactor| redactor.learn(scopes));
        if self.shows_all() {
            return;
        }
        for name in Redactor::too_short(scopes) {
            self.warn(format!(
                "secret variable \"{name}\" is too short (under 4 characters) to mask its value"
            ));
        }
    }

    /// The user asked to see secrets too.
    pub fn shows_all(&self) -> bool {
        self.with(Redactor::is_off)
    }

    fn change(&self, change: impl FnOnce(&mut Redactor)) {
        change(
            &mut self
                .redactor
                .write()
                .unwrap_or_else(PoisonError::into_inner),
        );
    }

    /// Each thing is reported once.
    fn warn(&self, text: String) {
        let mut gaps = self.gaps.lock().unwrap_or_else(PoisonError::into_inner);
        if gaps.told.insert(text.clone()) {
            gaps.waiting.push(text);
        }
    }

    /// What needs reporting and has not been.
    pub fn take_warnings(&self) -> Vec<String> {
        let mut gaps = self.gaps.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut gaps.waiting)
    }

    pub fn text(&self, text: &str) -> String {
        self.with(|redactor| redactor.text(text).into_owned())
    }

    pub fn header(&self, header: &Header) -> [String; 2] {
        self.with(|redactor| {
            let name = redactor.text(&header.name).into_owned();
            [name, redactor.field(&header.name, &header.value)]
        })
    }

    pub fn url(&self, url: &str) -> String {
        self.with(|redactor| redactor.url(url))
    }

    pub fn body(&self, text: &str) -> String {
        self.with(|redactor| redactor.body(text))
    }

    pub fn field(&self, name: &str, value: &str) -> String {
        self.with(|redactor| redactor.field(name, value))
    }

    pub fn named(&self, name: &str, value: &str) -> String {
        self.with(|redactor| redactor.named(name, value))
    }

    pub fn value(&self, value: Value) -> Value {
        self.with(|redactor| redactor.value(value))
    }

    pub fn part(&self, name: &str, value: Value) -> Value {
        self.with(|redactor| redactor.part(name, value))
    }

    /// Binary data cannot have text replaced without corrupting it, so any secret means dropping all of it.
    pub fn allows(&self, bytes: &[u8]) -> bool {
        let allowed = !self.with(|redactor| redactor.is_in(bytes));
        if !allowed {
            self.warn(
                "a binary body contains a secret, so it was left out of the report".to_owned(),
            );
        }
        allowed
    }

    fn with<T>(&self, look: impl FnOnce(&Redactor) -> T) -> T {
        look(&self.redactor.read().unwrap_or_else(PoisonError::into_inner))
    }
}

impl Listener for Masks {
    fn on(&self, event: &Event) {
        if let Event::Traffic { result, .. } = event {
            let mut all = true;
            self.change(|redactor| {
                for hop in hops(result) {
                    all &= redactor.learn_hop(hop);
                }
            });
            if !all && !self.shows_all() {
                self.warn(
                    "a body holds too many tokens, so only the first 10,000 are remembered; later ones that a script prints are not masked".to_owned(),
                );
            }
        }
    }

    fn reveal(&self, found: Reveal<'_>) {
        match found {
            Reveal::Scopes(scopes) => self.learn(scopes),
            Reveal::Variable(variable) => self.change(|redactor| redactor.learn_variable(variable)),
            Reveal::Login(auth) => self.change(|redactor| redactor.learn_auth(auth)),
            Reveal::Secret(value) => self.change(|redactor| redactor.hide_encoded(value)),
        }
    }
}
