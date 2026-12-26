use std::fs;

use s1post_dynamic::expression::{Context, Expression, Question, ResponseRef, Source};
use s1post_model::substitute;

use super::{Touched, Variables, escape::unescape};
use crate::redact::is_secret_name;

/// Biểu thức dùng biến có biểu thức khác: tối đa sâu chừng này.
const DEEPEST: usize = 10;

/// File lớn hơn mức này không phải khóa hay token, và ghép vào biến thì tốn bộ nhớ gấp nhiều lần.
const LARGEST_FILE: u64 = 16 << 20;

/// Nơi một biểu thức lấy giá trị, nhớ biểu thức đó nằm trong đoạn chữ nào của request.
pub(super) struct Inside<'a> {
    pub variables: &'a Variables<'a>,
    pub token: &'a str,
}

impl Context for Inside<'_> {
    fn variable(&self, name: &str) -> Option<String> {
        let variables = self.variables;
        if is_secret_name(name) {
            variables.touch(Touched::SECRET);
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
        let Some(value) = variables.plain(self.token, name) else {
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
            let value = variables.plain(self.token, name);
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
            return Some(unescape(&value));
        }
        if !variables.found.borrow().explains(self.token) {
            lacking(missing);
        }
        None
    }

    fn answer(&self, question: &Question) -> Option<String> {
        let variables = self.variables;
        if question.masked {
            variables.touch(Touched::SECRET);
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
pub(super) fn label(source: &Source) -> String {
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
