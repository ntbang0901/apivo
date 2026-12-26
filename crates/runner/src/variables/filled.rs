use std::collections::{BTreeSet, HashMap, HashSet};

use s1post_core::Variable;
use s1post_dynamic::expression::{Question, ResponseRef};
use s1post_model::{RequestDef, variable_names};
use serde_json::Value;

use super::{Variables, escape::unescape_all};
use crate::{comments::strip_json_comments, tokens::keep_used};

/// Những gì chỉ biết được trong lúc thay biến. Chữ đứng trước là cả đoạn nằm giữa hai cặp ngoặc.
#[derive(Debug, Default)]
pub(crate) struct Found {
    /// Mọi câu hỏi chưa được trả lời, kể cả câu có giá trị điền sẵn.
    pub questions: Vec<(String, Question)>,
    pub wanted: Vec<(String, ResponseRef)>,
    /// Mục còn phải hỏi két.
    pub items: Vec<(String, String)>,
    pub failed: HashMap<String, String>,
    /// Biến còn thiếu bên trong một biểu thức.
    pub lacking: HashMap<String, Vec<String>>,
    /// Giá trị do biểu thức tính ra, để biết mà che.
    pub derived: Vec<Variable>,
    /// Như `derived`, khi trong đó có một mục của két.
    pub unsealed: Vec<String>,
    /// Mục trong két đã đưa giá trị ra.
    pub given: BTreeSet<String>,
    pub escaped: bool,
}

/// Request đã thay biến, và những gì còn thiếu trong phần thật sự được dùng.
pub(crate) struct Filled {
    pub def: RequestDef,
    pub missing: Vec<String>,
    /// Tên các câu hỏi không có câu trả lời.
    pub unanswered: Vec<String>,
    /// Vì sao từng biểu thức không tính được.
    pub failed: Vec<String>,
    /// Response phải lấy về rồi thay lại từ đầu.
    pub wanted: Vec<ResponseRef>,
    /// Mục phải hỏi két rồi thay lại từ đầu.
    pub items: Vec<String>,
    pub questions: Vec<Question>,
    pub derived: Vec<Variable>,
    /// Giá trị tính ra từ mục trong két.
    pub unsealed: Vec<String>,
}

impl Variables<'_> {
    pub fn fill(self, def: &RequestDef, sends_body: impl Fn(&str) -> bool) -> Filled {
        let mut missing = vec![];
        let mut resolved = def.resolve(&self, &mut missing);
        let sends_body = sends_body(&resolved.method);
        if sends_body {
            strip_json_comments(&mut resolved);
        }
        let mut found = self.found.into_inner();
        // Trước khi bỏ dấu, vì `{{…}}` trong chữ do bên ngoài đưa vào không phải là biến.
        let missing = missing_in_use(&resolved, sends_body, missing);
        let mut filled = Filled {
            def: found.clean(resolved),
            missing: vec![],
            unanswered: vec![],
            failed: vec![],
            wanted: vec![],
            items: vec![],
            questions: vec![],
            derived: std::mem::take(&mut found.derived),
            unsealed: std::mem::take(&mut found.unsealed),
        };
        found.sort(missing, &mut filled);
        filled
    }
}

impl Found {
    /// Đã biết vì sao đoạn này chưa thay được, nên khỏi nói thêm là thiếu biến.
    pub fn explains(&self, token: &str) -> bool {
        self.failed.contains_key(token)
            || self.lacking.contains_key(token)
            || self.wanted.iter().any(|(place, _)| place == token)
            || self.items.iter().any(|(place, _)| place == token)
            || self.questions.iter().any(|(place, _)| place == token)
    }

    /// Bỏ những dấu đã chèn để giữ chữ do bên ngoài đưa vào.
    fn clean(&self, def: RequestDef) -> RequestDef {
        if !self.escaped {
            return def;
        }
        let mut value = def.to_value();
        unescape_all(&mut value);
        RequestDef::from_value(&value).unwrap_or(def)
    }

    /// Mỗi tên còn sót lại là vì thiếu biến, chưa trả lời, tính không được, hay còn chờ két hoặc response.
    fn sort(self, missing: Vec<String>, filled: &mut Filled) {
        let mut names = HashSet::new();
        for token in missing {
            let mut explained = false;
            for (_, item) in self.items.iter().filter(|(place, _)| *place == token) {
                explained = true;
                if !filled.items.contains(item) {
                    filled.items.push(item.clone());
                }
            }
            for (_, wanted) in self.wanted.iter().filter(|(place, _)| *place == token) {
                explained = true;
                if !filled.wanted.contains(wanted) {
                    filled.wanted.push(wanted.clone());
                }
            }
            if let Some(reason) = self.failed.get(&token) {
                explained = true;
                filled.failed.push(format!("{{{{{token}}}}}: {reason}"));
            }
            for (_, question) in self.questions.iter().filter(|(place, _)| *place == token) {
                explained = true;
                if names.insert(format!("?{}", question.name)) {
                    filled.unanswered.push(question.name.clone());
                }
            }
            let lacking = self.lacking.get(&token).cloned().unwrap_or_default();
            let lacking = if lacking.is_empty() && !explained {
                vec![token]
            } else {
                lacking
            };
            for name in lacking {
                if names.insert(name.clone()) {
                    filled.missing.push(name);
                }
            }
        }
        for (_, question) in self.questions {
            if !filled.questions.iter().any(|old| old.name == question.name) {
                filled.questions.push(question);
            }
        }
    }
}

/// Giữ lại những tên còn nằm trong phần thật sự được dùng.
fn missing_in_use(
    resolved: &RequestDef,
    sends_body: bool,
    mut missing: Vec<String>,
) -> Vec<String> {
    if missing.is_empty() {
        return missing;
    }
    let used = only_used(resolved, sends_body).to_value();
    let mut names = HashSet::new();
    collect_names(&used, &mut names);
    missing.retain(|name| names.contains(name.as_str()));
    missing
}

fn only_used(def: &RequestDef, sends_body: bool) -> RequestDef {
    let mut def = def.clone();
    def.description = None;
    def.extra.clear();
    if let Some(auth) = &mut def.auth {
        keep_used(auth);
    }
    def.headers
        .retain(|header| !header.disabled && !header.key.trim().is_empty());
    def.url.query.retain(|param| !param.disabled);
    def.url.hash = None;
    def.body = def.body.filter(|body| sends_body && !body.disabled);
    if let Some(body) = &mut def.body {
        body.urlencoded.retain(|param| !param.disabled);
        body.formdata.retain(|part| !part.disabled);
    }
    def
}

fn collect_names<'a>(value: &'a Value, found: &mut HashSet<&'a str>) {
    match value {
        Value::String(text) => found.extend(variable_names(text)),
        Value::Array(items) => items.iter().for_each(|item| collect_names(item, found)),
        Value::Object(map) => map.iter().for_each(|(key, value)| {
            found.extend(variable_names(key));
            collect_names(value, found);
        }),
        _ => {}
    }
}
