//! Cách viết biến trong file `.http` thành cách viết của s1post.

use std::collections::HashMap;

use s1post_store::id_from;

use crate::foreign;

/// Những gì một đoạn `{{ }}` có thể nhắc tới trong file đang đọc.
#[derive(Default)]
pub(super) struct Names {
    /// Tên request đặt bằng `# @name`, và ID của nó.
    pub requests: HashMap<String, String>,
    /// Biến lấy từ biến môi trường hay file `.env`.
    pub outside: Vec<String>,
    /// Chỗ không chuyển được, chờ ghi thành lời chú.
    pub lost: Vec<String>,
    /// Lệnh đặt biến mà script trước khi gửi của request đang đọc phải chạy. `None` khi chữ đang đổi
    /// không thuộc request nào, nên không có script để đặt.
    pub setup: Option<Vec<String>>,
}

pub(super) fn id_of(file: &str, name: &str) -> String {
    id_from(&format!("{file}#{name}"))
}

impl Names {
    pub fn convert(&mut self, text: &mut String) {
        if text.contains("{{") {
            *text = foreign::rewrite(text, "{{", "}}", &mut |inside| self.one(inside));
        }
    }

    fn one(&mut self, inside: &str) -> Option<String> {
        let inside = inside.trim();
        if let Some(system) = inside.strip_prefix('$') {
            let found = self.system(system);
            if found.is_none() {
                self.lost.push(format!("{{{{{inside}}}}}"));
            }
            return found;
        }
        // `{{%tên}}` là mã hóa để đặt vào URL.
        if let Some(name) = inside.strip_prefix('%') {
            return Some(format!("{{{{{name} | url}}}}"));
        }
        self.response(inside)
    }

    /// `{{login.response.body.$.token}}`
    fn response(&mut self, inside: &str) -> Option<String> {
        let (name, rest) = inside.split_once('.')?;
        let id = self.requests.get(name)?;
        let found = rest.strip_prefix("response.").and_then(|rest| {
            if let Some(path) = rest.strip_prefix("body.") {
                // XPath thì không có thứ tương ứng.
                match path {
                    "*" => Some(String::new()),
                    path if path.starts_with('$') => Some(path.to_owned()),
                    path if path.starts_with('/') => None,
                    path => Some(format!("$.{path}")),
                }
            } else {
                rest.strip_prefix("headers.")
                    .map(|header| format!("header:{header}"))
            }
        });
        let reference = found.and_then(|path| foreign::response_ref(name, id, &path, "auto"));
        if reference.is_none() && (rest.starts_with("response") || rest.starts_with("request")) {
            self.lost.push(format!("{{{{{inside}}}}}"));
        }
        reference
    }

    fn system(&mut self, system: &str) -> Option<String> {
        let (name, argument) = system.split_once(' ').unwrap_or((system, ""));
        let argument = argument.trim();
        let outside = |name: &str, names: &mut Vec<String>| {
            let name = name.trim_start_matches('%');
            names.push(name.to_owned());
            format!("{{{{{name}}}}}")
        };
        if let Some(variable) = name.strip_prefix("env.") {
            return Some(outside(variable, &mut self.outside));
        }
        match (name, argument) {
            ("processEnv" | "dotenv", name) if !name.is_empty() => {
                Some(outside(name, &mut self.outside))
            }
            ("shared", name) if !name.is_empty() => Some(format!("{{{{{name}}}}}")),
            ("guid" | "uuid" | "random.uuid", "") => Some("{{$guid}}".to_owned()),
            ("random.email", "") => Some("{{$randomEmail}}".to_owned()),
            ("datetime", "iso8601") => Some("{{$isoTimestamp}}".to_owned()),
            ("localDatetime", "iso8601") => {
                Some("{{$isoTimestamp | date('YYYY-MM-DDTHH:mm:ssZ')}}".to_owned())
            }
            ("randomInt", range) if !range.is_empty() => self.random(range),
            (name, "") => {
                let name = format!("${name}");
                s1post_dynamic::generate(&name).map(|_| format!("{{{{{name}}}}}"))
            }
            _ => None,
        }
    }

    /// `{{$randomInt 1 10}}` của REST Client lấy số từ 1 tới 9, còn biến động cùng tên không nhận khoảng.
    fn random(&mut self, range: &str) -> Option<String> {
        let mut bounds = range.split_whitespace().map(str::parse::<i32>);
        let (Some(Ok(low)), Some(Ok(high)), None) = (bounds.next(), bounds.next(), bounds.next())
        else {
            return None;
        };
        let width = i64::from(high) - i64::from(low);
        let setup = self.setup.as_mut().filter(|_| width > 0)?;
        let name = format!("randomInt_{}", setup.len() + 1);
        setup.push(format!(
            "pm.variables.set('{name}', Math.floor(Math.random() * {width}) + ({low}));"
        ));
        Some(format!("{{{{{name}}}}}"))
    }
}
