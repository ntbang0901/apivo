use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    fs,
};

use s1post_core::Scopes;
use s1post_core::Variable;
pub(crate) use s1post_core::value_in_request as text;
use s1post_dynamic::expression::{Context, Expression, Outcome, Question, ResponseRef, Source};
use s1post_model::{Lookup, RequestDef, substitute, variable_names};
use serde_json::Value;

use crate::{comments::strip_json_comments, files::FileAccess, redact::is_secret_name};

/// Biến môi trường của hệ điều hành dùng dạng `{{env:TÊN}}`.
const ENV_PREFIX: &str = "env:";

/// Biểu thức dùng biến có biểu thức khác: tối đa sâu chừng này.
const DEEPEST: usize = 10;

/// File lớn hơn mức này không phải khóa hay token, và ghép vào biến thì tốn bộ nhớ gấp nhiều lần.
const LARGEST_FILE: u64 = 16 << 20;

/// Chèn vào giữa hai dấu `{` của chữ do hàm, file hay response đưa ra, để nó không bị đọc thành biến.
/// Không có bước này thì server trả về `{{matKhau}}` là lấy được giá trị của biến đó.
const GUARD: char = '\u{10F5E1}';

/// Tra biến cho một request: các phạm vi của Postman, rồi tới `env:`, biến động và biểu thức.
pub(crate) struct Variables<'a> {
    pub scopes: &'a Scopes,
    pub environment: &'a HashMap<String, String>,
    pub files: &'a FileAccess,
    pub answers: &'a HashMap<String, String>,
    /// Response đã lấy về, hoặc vì sao không lấy được.
    pub responses: &'a HashMap<ResponseRef, Result<String, String>>,
    /// Dùng giá trị điền sẵn của câu hỏi chưa ai trả lời.
    pub defaults: bool,
    pub found: RefCell<Found>,
    pub depth: Cell<usize>,
    /// Biểu thức đang tính có đụng tới một giá trị bí mật.
    pub touched: Cell<bool>,
}

/// Những gì chỉ biết được trong lúc thay biến. Khóa là cả đoạn chữ nằm giữa hai cặp ngoặc.
#[derive(Debug, Default)]
pub(crate) struct Found {
    /// Mọi câu hỏi chưa được trả lời, kể cả câu có giá trị điền sẵn.
    pub questions: Vec<(String, Question)>,
    pub wanted: Vec<(String, ResponseRef)>,
    pub failed: HashMap<String, String>,
    /// Biến còn thiếu bên trong một biểu thức.
    pub lacking: HashMap<String, Vec<String>>,
    /// Giá trị do biểu thức tính ra, để biết mà che.
    pub derived: Vec<Variable>,
    guarded: bool,
}

impl<'a> Variables<'a> {
    fn scoped(&self, name: &str) -> Option<String> {
        let found = self.scopes.find(name)?;
        if found.kind.as_deref() == Some("secret") {
            self.touched.set(true);
        }
        Some(text(&found.value))
    }

    fn plain(&self, name: &str) -> Option<String> {
        if let Some(value) = self.scoped(name) {
            return Some(value);
        }
        if let Some(name) = name.strip_prefix(ENV_PREFIX) {
            return self.environment.get(name).cloned();
        }
        if name.starts_with('$') {
            return s1post_dynamic::generate(name);
        }
        None
    }

    fn compute(&self, token: &str, expression: &Expression) -> Option<String> {
        let outer = self.depth.get() > 0;
        let touched = self.touched.replace(false);
        let inside = Inside {
            variables: self,
            token,
        };
        let outcome = expression.evaluate(&inside);
        let secret = self.touched.get();
        self.touched.set(touched || secret);
        match outcome {
            Outcome::Value(value) => {
                let mut found = self.found.borrow_mut();
                if !outer {
                    found.derived.push(Variable {
                        kind: secret.then(|| "secret".to_owned()),
                        ..Variable::new(label(&expression.source), value.as_str())
                    });
                }
                let guarded = guard(&value);
                found.guarded |= guarded.len() > value.len();
                Some(guarded)
            }
            Outcome::Missing => None,
            Outcome::Failed(reason) => {
                let mut found = self.found.borrow_mut();
                found.failed.entry(token.to_owned()).or_insert(reason);
                None
            }
        }
    }
}

impl Lookup for Variables<'_> {
    fn get(&self, name: &str) -> Option<String> {
        if let Some(value) = self.plain(name) {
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

/// Nơi một biểu thức lấy giá trị, nhớ biểu thức đó nằm trong đoạn chữ nào của request.
struct Inside<'a> {
    variables: &'a Variables<'a>,
    token: &'a str,
}

impl Context for Inside<'_> {
    fn variable(&self, name: &str) -> Option<String> {
        let variables = self.variables;
        if is_secret_name(name) {
            variables.touched.set(true);
        }
        let lacking = |names: Vec<String>| {
            let mut found = variables.found.borrow_mut();
            let list = found.lacking.entry(self.token.to_owned()).or_default();
            for name in names {
                if !list.contains(&name) {
                    list.push(name);
                }
            }
        };
        let Some(value) = variables.plain(name) else {
            lacking(vec![name.to_owned()]);
            return None;
        };
        let depth = variables.depth.get();
        if depth >= DEEPEST {
            let reason = format!("biến {name} trỏ vòng về chính nó");
            let mut found = variables.found.borrow_mut();
            found.failed.entry(self.token.to_owned()).or_insert(reason);
            return None;
        }
        variables.depth.set(depth + 1);
        let mut missing = vec![];
        let nested = |name: &str| {
            let value = variables.plain(name);
            value.or_else(|| match Expression::parse(name)? {
                Ok(expression) => variables.compute(self.token, &expression),
                Err(reason) => {
                    let mut found = variables.found.borrow_mut();
                    found.failed.entry(self.token.to_owned()).or_insert(reason);
                    None
                }
            })
        };
        let value = substitute(&value, &nested, &mut missing);
        variables.depth.set(depth);
        if missing.is_empty() {
            return Some(unguard(&value));
        }
        let known = {
            let found = variables.found.borrow();
            let of = |token: &str| token == self.token;
            found.failed.contains_key(self.token)
                || found.wanted.iter().any(|(token, _)| of(token))
                || found.questions.iter().any(|(token, _)| of(token))
                || found.lacking.contains_key(self.token)
        };
        if !known {
            lacking(missing);
        }
        None
    }

    fn answer(&self, question: &Question) -> Option<String> {
        let variables = self.variables;
        if question.masked {
            variables.touched.set(true);
        }
        let given = variables.answers.get(&question.name).cloned();
        // Dòng lệnh không hỏi được ai, nên nhận câu trả lời qua một biến tên `?Mã OTP`.
        let given = given.or_else(|| variables.scoped(&format!("?{}", question.name)));
        given.or_else(|| {
            let mut found = variables.found.borrow_mut();
            found
                .questions
                .push((self.token.to_owned(), question.clone()));
            question.default.clone().filter(|_| variables.defaults)
        })
    }

    fn file(&self, path: &str) -> Result<Vec<u8>, String> {
        let real = self
            .variables
            .files
            .resolve(path)
            .map_err(|error| error.to_string())?;
        let size = fs::metadata(&real).map_or(0, |about| about.len());
        if size > LARGEST_FILE {
            return Err(format!("file {path} lớn quá, $file chỉ đọc tới 16 MB"));
        }
        fs::read(&real).map_err(|error| format!("không đọc được file {path}: {error}"))
    }

    fn response(&self, wanted: &ResponseRef) -> Result<Option<String>, String> {
        match self.variables.responses.get(wanted) {
            Some(Ok(value)) => Ok(Some(value.clone())),
            Some(Err(reason)) => Err(reason.clone()),
            None => {
                let mut found = self.variables.found.borrow_mut();
                found.wanted.push((self.token.to_owned(), wanted.clone()));
                Ok(None)
            }
        }
    }
}

/// Tên dùng để đoán giá trị này có phải bí mật không.
fn label(source: &Source) -> String {
    match source {
        Source::Variable(name) => name.clone(),
        Source::Question(question) => question.name.clone(),
        Source::File(path) => path.rsplit(['/', '\\']).next().unwrap_or(path).to_owned(),
        Source::Response(wanted) => {
            let mut names = wanted
                .path
                .split(|letter: char| !letter.is_alphanumeric() && letter != '_' && letter != '-');
            let last = names.rfind(|name| !name.is_empty());
            last.unwrap_or_default().to_owned()
        }
    }
}

fn guard(value: &str) -> String {
    if !value.contains("{{") {
        return value.to_owned();
    }
    let mut out = String::with_capacity(value.len() + 8);
    let mut letters = value.chars().peekable();
    while let Some(letter) = letters.next() {
        out.push(letter);
        if letter == '{' && letters.peek() == Some(&'{') {
            out.push(GUARD);
        }
    }
    out
}

fn unguard(value: &str) -> String {
    value.replace(GUARD, "")
}

impl Found {
    /// Bỏ những dấu đã chèn để giữ chữ do bên ngoài đưa vào.
    pub fn clean(&self, def: RequestDef) -> RequestDef {
        if !self.guarded {
            return def;
        }
        let mut value = def.to_value();
        unguard_all(&mut value);
        RequestDef::from_value(&value).unwrap_or(def)
    }
}

fn unguard_all(value: &mut Value) {
    match value {
        Value::String(text) => *text = unguard(text),
        Value::Array(items) => items.iter_mut().for_each(unguard_all),
        Value::Object(map) => {
            let fields = std::mem::take(map);
            map.extend(fields.into_iter().map(|(key, mut value)| {
                unguard_all(&mut value);
                (unguard(&key), value)
            }));
        }
        _ => {}
    }
}

/// Request đã thay biến, và những gì còn thiếu trong phần thật sự được gửi.
pub(crate) struct Filled {
    pub def: RequestDef,
    pub missing: Vec<String>,
    /// Tên các câu hỏi không có câu trả lời.
    pub unanswered: Vec<String>,
    /// Vì sao từng biểu thức không tính được.
    pub failed: Vec<String>,
    /// Response phải lấy về rồi thay lại từ đầu.
    pub wanted: Vec<ResponseRef>,
    pub questions: Vec<Question>,
    pub derived: Vec<Variable>,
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
            questions: vec![],
            derived: std::mem::take(&mut found.derived),
        };
        found.sort(missing, &mut filled);
        filled
    }
}

impl Found {
    /// Mỗi tên còn sót lại là vì thiếu biến, chưa trả lời, tính không được, hay còn chờ response.
    fn sort(self, missing: Vec<String>, filled: &mut Filled) {
        let mut names = HashSet::new();
        for token in missing {
            let mut explained = false;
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

/// Giữ lại những tên còn nằm trong phần thật sự được gửi.
fn missing_in_use(
    resolved: &RequestDef,
    sends_body: bool,
    mut missing: Vec<String>,
) -> Vec<String> {
    if missing.is_empty() {
        return missing;
    }
    let sent = only_sent(resolved, sends_body).to_value();
    let mut used = HashSet::new();
    collect_names(&sent, &mut used);
    missing.retain(|name| used.contains(name.as_str()));
    missing
}

fn only_sent(def: &RequestDef, sends_body: bool) -> RequestDef {
    let mut def = def.clone();
    def.description = None;
    def.extra.clear();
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
