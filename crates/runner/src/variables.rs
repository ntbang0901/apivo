mod escape;
mod filled;
mod inside;

use std::{
    cell::{Cell, RefCell},
    collections::{BTreeSet, HashMap},
};

pub(crate) use s1post_core::value_in_request as text;
use s1post_core::{Scopes, Variable};
use s1post_dynamic::expression::{Expression, Outcome, ResponseRef};
use s1post_model::{Lookup, RequestDef};

pub(crate) use filled::Filled;
use filled::Found;
use inside::{Inside, label};

use crate::{
    files::FileAccess,
    vault::{Taken, VAULT_PREFIX},
};

/// Biến môi trường của hệ điều hành dùng dạng `{{env:TÊN}}`.
const ENV_PREFIX: &str = "env:";

/// Tra biến cho một request: két, các phạm vi của Postman, rồi tới `env:`, biến động và biểu thức.
pub(crate) struct Variables<'a> {
    pub scopes: &'a Scopes,
    pub environment: &'a HashMap<String, String>,
    pub files: &'a FileAccess,
    pub answers: &'a HashMap<String, String>,
    /// Response đã lấy về, hoặc vì sao không lấy được.
    pub responses: &'a HashMap<ResponseRef, Result<String, String>>,
    /// Những mục đã hỏi két. `None` khi lần chạy này không có két.
    pub vault: Option<&'a Taken>,
    /// Tên dataset, nguồn và view, tra sau mọi biến.
    pub names: &'a HashMap<String, String>,
    /// Dùng giá trị điền sẵn của câu hỏi chưa ai trả lời.
    pub defaults: bool,
    pub found: RefCell<Found>,
    pub depth: Cell<usize>,
    /// Biểu thức đang tính có đụng tới giá trị nào phải giấu.
    pub touched: Cell<Touched>,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Touched {
    secret: bool,
    vault: bool,
}

impl Touched {
    const SECRET: Self = Self {
        secret: true,
        vault: false,
    };
    const VAULT: Self = Self {
        secret: true,
        vault: true,
    };

    fn or(self, other: Self) -> Self {
        Self {
            secret: self.secret || other.secret,
            vault: self.vault || other.vault,
        }
    }
}

impl Variables<'_> {
    fn touch(&self, what: Touched) {
        self.touched.set(self.touched.get().or(what));
    }

    fn scoped(&self, name: &str) -> Option<String> {
        let found = self.scopes.find(name)?;
        if found.kind.as_deref() == Some("secret") {
            self.touch(Touched::SECRET);
        }
        Some(text(&found.value))
    }

    /// `token` là cả đoạn chữ giữa hai cặp ngoặc có nhắc tới `name`.
    fn plain(&self, token: &str, name: &str) -> Option<String> {
        if let (Some(taken), Some(item)) = (self.vault, name.strip_prefix(VAULT_PREFIX)) {
            let mut found = self.found.borrow_mut();
            match taken.get(item) {
                // Mục trong két thắng biến trùng tên của collection, nên phải hỏi két trước.
                None => {
                    found.items.push((token.to_owned(), item.to_owned()));
                    return None;
                }
                Some(Some(secret)) => {
                    found.given.insert(item.to_owned());
                    self.touch(Touched::VAULT);
                    // Bí mật là chữ nguyên: mật khẩu có `{{` vẫn phải tới nơi y như người dùng gõ.
                    let value = escape::escape(&secret.value);
                    found.escaped |= value.len() > secret.value.len();
                    return Some(value);
                }
                Some(None) => {}
            }
        }
        if let Some(value) = self.scoped(name) {
            return Some(value);
        }
        if let Some(name) = name.strip_prefix(ENV_PREFIX) {
            return self.environment.get(name).cloned();
        }
        if name.starts_with('$') {
            return s1post_dynamic::generate(name);
        }
        self.names.get(name).cloned()
    }

    fn compute(&self, token: &str, expression: &Expression) -> Option<String> {
        let is_inner = self.depth.get() > 0;
        let before = self.touched.take();
        let outcome = expression.evaluate(&Inside {
            variables: self,
            token,
        });
        let own = self.touched.get();
        self.touch(before);
        match outcome {
            Outcome::Value(value) => {
                let mut found = self.found.borrow_mut();
                if own.vault {
                    found.unsealed.push(value.clone());
                } else if !is_inner {
                    found.derived.push(Variable {
                        kind: own.secret.then(|| "secret".to_owned()),
                        ..Variable::new(label(&expression.source), value.as_str())
                    });
                }
                let escaped = escape::escape(&value);
                found.escaped |= escaped.len() > value.len();
                Some(escaped)
            }
            Outcome::Missing => None,
            Outcome::Failed(reason) => {
                let mut found = self.found.borrow_mut();
                found.failed.entry(token.to_owned()).or_insert(reason);
                None
            }
        }
    }

    /// Những mục trong két mà `part` (chưa thay biến) dùng tới, kể cả qua biến khác và qua hàm.
    pub fn items_in(&self, part: &RequestDef) -> BTreeSet<String> {
        self.found.borrow_mut().given.clear();
        part.resolve(self, &mut vec![]);
        std::mem::take(&mut self.found.borrow_mut().given)
    }
}

impl Lookup for Variables<'_> {
    fn get(&self, name: &str) -> Option<String> {
        if let Some(value) = self.plain(name, name) {
            return Some(value);
        }
        match Expression::parse(name)? {
            Ok(expression) => self.compute(name, &expression),
            Err(reason) => {
                let mut found = self.found.borrow_mut();
                found.failed.entry(name.to_owned()).or_insert(reason);
                None
            }
        }
    }
}
