//! Giá trị của `{{tên}}` trong câu SQL và tham số của dataset. App và dòng lệnh dùng chung.

use std::{cell::RefCell, collections::HashMap};

use s1post_core::{Scopes, value_in_request};
use s1post_model::substitute;

use crate::{
    Cell, Trouble, cell_of_text,
    sql::{self, Bound, Dialect},
};

/// Những biến một câu dùng được: biến trong `scopes`, `{{env:TÊN}}`, rồi tới biến động.
pub struct Known<'a> {
    scopes: &'a Scopes,
    named: Option<&'a HashMap<String, String>>,
    /// Các giá trị `{{env:TÊN}}` đã đưa ra. Chúng thường là mật khẩu.
    given: RefCell<Vec<String>>,
}

impl<'a> Known<'a> {
    pub fn new(scopes: &'a Scopes) -> Self {
        Self {
            scopes,
            named: None,
            given: RefCell::default(),
        }
    }

    /// `named` là những gì người chạy cho đọc qua `{{env:TÊN}}`. View có thể do người khác viết, nên
    /// không bao giờ tự lấy từ biến môi trường của máy.
    pub fn with_named(scopes: &'a Scopes, named: &'a HashMap<String, String>) -> Self {
        Self {
            named: Some(named),
            ..Self::new(scopes)
        }
    }

    fn lookup(&self, name: &str) -> Option<String> {
        if let Some(found) = self.scopes.find(name) {
            return Some(value_in_request(&found.value));
        }
        if let Some(name) = name.strip_prefix("env:") {
            let found = self.named?.get(name).cloned();
            self.given.borrow_mut().extend(found.clone());
            return found;
        }
        if name.starts_with('$') {
            return s1post_dynamic::generate(name);
        }
        None
    }

    fn fill(&self, text: &str) -> String {
        substitute(text, &|name: &str| self.lookup(name), &mut vec![])
    }

    /// Tham số người dùng gõ: được thay biến, rồi trông như số thì là số.
    pub fn param(&self, text: &str) -> Cell {
        cell_of_text(&self.fill(text))
    }

    /// Ghép giá trị vào câu, và nhớ những giá trị bí mật mà câu mang theo.
    pub fn bind(&self, typed: &str, params: &[Cell]) -> Result<Bound, Trouble> {
        let value = |name: &str| Some(self.fill(&self.lookup(name)?));
        let bound = sql::bind(typed, params, &value, Dialect::Sqlite)?;
        Ok(self.with_secrets(bound))
    }

    /// Như [`Known::bind`] cho câu viết trong script, nơi `{{x}}` không được thay.
    pub fn bind_as_written(&self, typed: &str, params: &[Cell]) -> Result<Bound, Trouble> {
        let bound = sql::bind_as_written(typed, params, Dialect::Sqlite)?;
        Ok(self.with_secrets(bound))
    }

    fn with_secrets(&self, mut bound: Bound) -> Bound {
        let params: Vec<String> = bound.params.iter().map(Cell::to_text).collect();
        let all = [
            &self.scopes.local,
            &self.scopes.data,
            &self.scopes.environment,
            &self.scopes.collection,
            &self.scopes.globals,
        ];
        let secrets = (all.into_iter())
            .flat_map(|scope| &scope.values)
            .filter(|variable| variable.kind.as_deref() == Some("secret") && !variable.disabled)
            .map(|variable| value_in_request(&variable.value))
            .chain(self.given.take())
            .filter(|secret| !secret.is_empty())
            .filter(|secret| {
                // Giá trị ghép vào giữa hai dấu nháy thì dấu nháy của nó được viết đôi.
                bound.sql.contains(&secret.replace('\'', "''"))
                    || bound.sql.contains(&secret.replace('"', "\"\""))
                    || bound.sql.contains(secret)
                    || params.iter().any(|param| param.contains(secret))
            })
            .collect();
        bound.secrets = secrets;
        bound
    }
}
