//! Assertion lấy giá trị bằng JSONPath hay XPath.

use super::{BODY, Checks};
use crate::legacy::{
    paths::{self, XPathResult},
    regex,
    script::literal,
    short,
};

impl Checks<'_> {
    pub(super) fn json(
        &mut self,
        kind: &str,
        field: &dyn Fn(&str) -> String,
        name: &dyn Fn(String) -> String,
    ) {
        let written = field("path");
        let path = (self.expand)(written.trim());
        let Some(steps) = paths::json_path(&path) else {
            if path.contains("{{") && matches!(kind, "JsonPath Match" | "JsonPath Existence Match")
            {
                let expected = (self.expand)(field("content").trim());
                let wildcards = field("allowWildcards") == "true";
                return self.json_late(kind, &path, &expected, wildcards);
            }
            self.notes.push(format!(
                "JSONPath \"{path}\" chưa chuyển được, assertion bị bỏ"
            ));
            return;
        };
        let source = "pm.response.json()";
        let expected = (self.expand)(field("content").trim());
        let (title, check) = match kind {
            "JsonPath Existence Match" => {
                let found = self.script.json_all(source, &steps);
                let not = if expected == "false" { "" } else { "not." };
                (
                    format!(
                        "{} {path}",
                        if expected == "false" {
                            "Không có"
                        } else {
                            "Có"
                        }
                    ),
                    format!("pm.expect({found}).to.{not}be.empty;"),
                )
            }
            "JsonPath Count" => {
                let found = self.script.json_all(source, &steps);
                (
                    format!("{path} có {expected} phần tử"),
                    format!(
                        "pm.expect(String({found}.length)).to.eql({});",
                        literal(&expected)
                    ),
                )
            }
            "JsonPath RegEx Match" => {
                let value = self.script.json_value(source, &steps);
                let value = self.script.as_text(&value);
                let pattern = (self.expand)(&field("regEx"));
                (
                    format!("{path} khớp {}", short(&pattern)),
                    format!(
                        "pm.expect({value}).to.match({});",
                        regex::anywhere(&pattern, "")
                    ),
                )
            }
            _ => {
                let value = self.script.json_value(source, &steps);
                let value = self.script.as_text(&value);
                // SoapUI so dạng chữ, và viết lại object theo một dòng.
                let expected = serde_json::from_str::<serde_json::Value>(&expected)
                    .ok()
                    .filter(|one| one.is_object() || one.is_array())
                    .map_or(expected, |one| one.to_string());
                let wildcards = field("allowWildcards") == "true";
                (
                    format!("{path} là {}", short(&expected)),
                    self.equals(&value, &expected, wildcards),
                )
            }
        };
        self.script.test(&name(title), &check);
    }

    /// Dòng kiểm chữ `value` bằng `expected`. Với `wildcards`, `*` khớp chuỗi bất kỳ.
    fn equals(&mut self, value: &str, expected: &str, wildcards: bool) -> String {
        let wanted = literal(expected);
        match wildcards && (expected.contains('*') || expected.contains("{{")) {
            true => format!(
                "pm.expect({value}).to.match({});",
                self.script.wildcard(&wanted)
            ),
            false => format!("pm.expect({value}).to.eql({wanted});"),
        }
    }

    pub(super) fn xpath(
        &mut self,
        path: &str,
        content: &str,
        wildcards: bool,
        name: &dyn Fn(String) -> String,
    ) {
        let path = (self.expand)(path.trim());
        let expected = (self.expand)(content.trim());
        // Khai báo không gian tên đứng trước làm tên test dài mà không nói gì thêm.
        let mut shown = path.as_str();
        while shown.starts_with("declare ") {
            shown = shown
                .split_once(';')
                .map_or("", |(_, rest)| rest.trim_start());
        }
        let shown = shown.trim().to_owned();
        if shown.is_empty() {
            return;
        }
        let Some(found) = paths::xpath(&path) else {
            self.notes.push(format!(
                "XPath \"{shown}\" chưa chuyển được, assertion bị bỏ"
            ));
            return;
        };
        let title = name(format!("{shown} là {}", short(&expected)));
        if expected.starts_with('<') && found.result == XPathResult::Values {
            let (value, wanted) = self.script.xml_shapes(BODY, &found, &expected);
            self.script
                .test(&title, &format!("pm.expect({value}).to.eql({wanted});"));
            return;
        }
        let value = self.script.xpath(BODY, &found);
        let value = match found.result {
            XPathResult::Values if found.compare.is_none() => format!("({value} ?? '')"),
            _ => value,
        };
        let check = self.equals(&format!("String({value})"), &expected, wildcards);
        self.script.test(&title, &check);
    }
}
