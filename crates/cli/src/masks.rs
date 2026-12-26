use std::{
    collections::HashSet,
    sync::{Arc, Mutex, PoisonError, RwLock},
};

use s1post_core::{Header, Scopes};
use s1post_model::Collection;
use s1post_runner::{Event, Listener, Redactor, Reveal, hops};
use serde_json::Value;

/// Bộ che bí mật dùng chung cho terminal và mọi báo cáo.
///
/// Phải nghe sự kiện trước các báo cáo, vì mỗi lượt gửi có thể đem về một bí mật mới.
#[derive(Clone)]
pub struct Masks {
    redactor: Arc<RwLock<Redactor>>,
    /// Những chỗ không che được, chưa báo cho người dùng.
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

    /// Nhớ những gì collection dùng để đăng nhập. Gọi trước [`Masks::learn`].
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
                "biến bí mật \"{name}\" quá ngắn (dưới 4 ký tự) nên không che được giá trị của nó"
            ));
        }
    }

    /// Người dùng đòi hiện cả bí mật.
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

    /// Mỗi điều chỉ báo một lần.
    fn warn(&self, text: String) {
        let mut gaps = self.gaps.lock().unwrap_or_else(PoisonError::into_inner);
        if gaps.told.insert(text.clone()) {
            gaps.waiting.push(text);
        }
    }

    /// Những điều cần báo mà chưa báo.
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

    /// Dữ liệu nhị phân thì không thay chữ được mà không làm hỏng nó, nên có bí mật là phải bỏ cả.
    pub fn allows(&self, bytes: &[u8]) -> bool {
        let allowed = !self.with(|redactor| redactor.is_in(bytes));
        if !allowed {
            self.warn("có body nhị phân chứa bí mật nên không ghi body đó vào báo cáo".to_owned());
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
                    "có body chứa quá nhiều token nên chỉ nhớ 10.000 cái đầu, script in lại những cái sau thì không che được".to_owned(),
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
