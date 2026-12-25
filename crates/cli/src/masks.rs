use std::sync::{Arc, PoisonError, RwLock};

use s1post_core::Scopes;
use s1post_model::Collection;
use s1post_runner::{Event, Listener, Redactor};
use serde_json::Value;

/// Bộ che bí mật dùng chung cho terminal và mọi báo cáo.
///
/// Phải nghe sự kiện trước các báo cáo, vì script có thể vừa đổi giá trị của một biến bí mật.
#[derive(Clone)]
pub struct Masks(Arc<RwLock<Redactor>>);

impl Masks {
    pub fn new(redactor: Redactor) -> Self {
        Self(Arc::new(RwLock::new(redactor)))
    }

    /// Nhớ những gì collection dùng để đăng nhập. Gọi trước [`Masks::learn`].
    pub fn learn_logins(&self, collection: &Collection) {
        self.change(|redactor| redactor.learn_logins(collection));
    }

    pub fn learn(&self, scopes: &Scopes) {
        self.change(|redactor| redactor.learn(scopes));
    }

    fn change(&self, change: impl FnOnce(&mut Redactor)) {
        change(&mut self.0.write().unwrap_or_else(PoisonError::into_inner));
    }

    pub fn text(&self, text: &str) -> String {
        self.with(|redactor| redactor.text(text).into_owned())
    }

    pub fn header(&self, name: &str, value: &str) -> String {
        self.with(|redactor| redactor.header(name, value))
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

    pub fn value(&self, value: &Value) -> Value {
        self.with(|redactor| redactor.value(value))
    }

    fn with<T>(&self, look: impl FnOnce(&Redactor) -> T) -> T {
        look(&self.0.read().unwrap_or_else(PoisonError::into_inner))
    }
}

impl Listener for Masks {
    fn on(&self, event: &Event) {
        if let Event::ItemFinished(report) | Event::ItemRetried(report) = event {
            self.learn(&report.scopes);
        }
    }
}
