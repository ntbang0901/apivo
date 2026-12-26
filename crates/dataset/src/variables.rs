//! Giá trị của `{{tên}}` trong câu SQL và tham số của dataset. App và dòng lệnh dùng chung.

use std::{cell::Cell as Flag, collections::HashMap};

use s1post_core::{Scopes, value_in_request};
use s1post_model::substitute;

use crate::{Cell, cell_of_text, sql::Bound};

/// Những biến một câu dùng được: biến trong `scopes`, `{{env:TÊN}}`, rồi tới biến động.
pub struct Known<'a> {
    scopes: &'a Scopes,
    named: Option<&'a HashMap<String, String>>,
    /// Đã có ai hỏi tới `{{env:TÊN}}` chưa. Giá trị đó thường là mật khẩu.
    asked_named: Flag<bool>,
}

impl<'a> Known<'a> {
    pub fn new(scopes: &'a Scopes) -> Self {
        Self {
            scopes,
            named: None,
            asked_named: Flag::new(false),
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
            self.asked_named
                .set(self.asked_named.get() || found.is_some());
            return found;
        }
        if name.starts_with('$') {
            return s1post_dynamic::generate(name);
        }
        None
    }

    /// Giá trị của biến, đã thay cả biến lồng trong nó.
    pub fn value(&self, name: &str) -> Option<String> {
        Some(self.fill(&self.lookup(name)?))
    }

    fn fill(&self, text: &str) -> String {
        substitute(text, &|name: &str| self.lookup(name), &mut vec![])
    }

    /// Tham số người dùng gõ: được thay biến, rồi trông như số thì là số.
    pub fn param(&self, text: &str) -> Cell {
        cell_of_text(&self.fill(text))
    }

    /// Câu đã ghép này có mang giá trị bí mật không. Kết quả của nó thì không được ghi ra đĩa.
    pub fn put_secret_in(&self, bound: &Bound) -> bool {
        self.asked_named.get() || carries_secret(self.scopes, bound)
    }
}

/// Như [`Known::put_secret_in`] cho câu không thay biến, chỉ có tham số do script đưa.
pub(crate) fn carries_secret(scopes: &Scopes, bound: &Bound) -> bool {
    let params: Vec<String> = bound.params.iter().map(Cell::to_text).collect();
    let all = [
        &scopes.local,
        &scopes.data,
        &scopes.environment,
        &scopes.collection,
        &scopes.globals,
    ];
    (all.into_iter())
        .flat_map(|scope| &scope.values)
        .filter(|variable| variable.kind.as_deref() == Some("secret") && !variable.disabled)
        .map(|variable| value_in_request(&variable.value))
        .filter(|secret| !secret.is_empty())
        .any(|secret| {
            // Giá trị ghép vào giữa hai dấu nháy thì dấu nháy của nó được viết đôi.
            let forms = [
                secret.replace('\'', "''"),
                secret.replace('"', "\"\""),
                secret,
            ];
            forms.iter().any(|form| bound.sql.contains(form))
                || params.iter().any(|param| param.contains(&forms[2]))
        })
}
