//! Extractor và assertion thành script `pm`.

use super::{
    functions::{Found, expand},
    jsr,
    plan::{Node, flag, items, prop},
};
use crate::legacy::{
    paths,
    script::{Script, literal},
    variables::clean,
};

pub struct Checks<'s> {
    pub before: &'s mut Script,
    pub after: &'s mut Script,
    pub found: &'s mut Found,
    pub notes: Vec<String>,
    /// Code không chuyển được, giữ trong mô tả của request.
    pub kept: Vec<String>,
}

const BODY: &str = "pm.response.text()";

/// Với một mẫu: chuỗi `to.…` của `pm.expect`, và biểu thức đúng sai trên `value`.
type Comparison = fn(&str) -> (String, String);

/// Chữ nhiều dòng trong một khối, để biến tạm của các extractor không đụng nhau.
fn block(code: &str) -> String {
    format!("{{\n  {}\n}}", code.replace('\n', "\n  "))
}

fn set(name: &str, value: &str) -> String {
    format!("pm.collectionVariables.set({}, {value});", quoted(name))
}

fn quoted(text: &str) -> String {
    serde_json::Value::String(text.to_owned()).to_string()
}

/// Cờ viết đầu biểu thức của Java, như `(?i)`, thành cờ của JavaScript.
fn java_regex(pattern: &str) -> (&str, String) {
    let Some(rest) = pattern.strip_prefix("(?") else {
        return (pattern, String::new());
    };
    match rest.split_once(')') {
        Some((flags, rest)) if !flags.is_empty() && flags.chars().all(|c| "ims".contains(c)) => {
            (rest, flags.to_owned())
        }
        _ => (pattern, String::new()),
    }
}

fn regex(pattern: &str, more: &str) -> String {
    let (pattern, flags) = java_regex(pattern);
    let flags = format!("{more}{flags}");
    if flags.is_empty() {
        format!("new RegExp({})", literal(pattern))
    } else {
        format!("new RegExp({}, '{flags}')", literal(pattern))
    }
}

/// Phần của response mà extractor đọc.
fn source(field: &str) -> &'static str {
    match field {
        "true" => "pm.response.headers.toString()",
        "URL" => "pm.request.url.toString()",
        "code" => "String(pm.response.code)",
        "message_body" | "message" => "pm.response.status",
        _ => BODY,
    }
}

/// `1` là lần khớp đầu, `0` là ngẫu nhiên, số âm là mọi lần.
fn picked(number: i64) -> Option<String> {
    match number {
        0 => Some("found[Math.floor(Math.random() * found.length)]".into()),
        number @ 1.. => Some(format!("found[{}]", number - 1)),
        _ => None,
    }
}

/// Đặt biến từ danh sách `found`, mỗi phần tử đổi thành chữ bằng `text`.
fn keep(name: &str, number: i64, default: &str, text: &str) -> String {
    match picked(number) {
        Some(one) => set(
            name,
            &format!(
                "{one} === undefined ? {default} : {}",
                text.replace("$", &one)
            ),
        ),
        None => format!(
            "found.forEach((one, index) => pm.collectionVariables.set(`{name}_${{index + 1}}`, {}));\n{}",
            text.replace('$', "one"),
            set(&format!("{name}_matchNr"), "String(found.length)")
        ),
    }
}

impl Checks<'_> {
    fn text(&mut self, node: &Node, name: &str) -> String {
        expand(prop(node.element, name).trim(), self.found)
    }

    pub fn extractor(&mut self, node: &Node) {
        match node.kind() {
            "JSONPostProcessor" | "JSONPathExtractor" => self.json_extractor(node),
            "RegexExtractor" => self.regex_extractor(node),
            "BoundaryExtractor" => self.boundary_extractor(node),
            "XPathExtractor" | "XPath2Extractor" => self.xpath_extractor(node),
            "HtmlExtractor" => self.html_extractor(node),
            "DebugPostProcessor" => {}
            "JSR223PostProcessor" | "BeanShellPostProcessor" => self.code(node, true),
            kind => self
                .notes
                .push(format!("post-processor {kind} chưa chuyển được")),
        }
    }

    fn json_extractor(&mut self, node: &Node) {
        let list = |name: &str| -> Vec<String> {
            let found = prop(node.element, name);
            found.split(';').map(|one| one.trim().to_owned()).collect()
        };
        // Bản plugin cũ đặt tên khác.
        let is_plugin = node.kind() == "JSONPathExtractor";
        let (names, paths_list, numbers, defaults) = if is_plugin {
            (list("VAR"), list("JSONPATH"), vec![], list("DEFAULT"))
        } else {
            (
                list("JSONPostProcessor.referenceNames"),
                list("JSONPostProcessor.jsonPathExprs"),
                list("JSONPostProcessor.match_numbers"),
                list("JSONPostProcessor.defaultValues"),
            )
        };
        for (index, name) in names.iter().enumerate() {
            let written = paths_list.get(index).map_or("", String::as_str);
            let path = expand(written, self.found);
            let Some(steps) = paths::json_path(&path) else {
                self.notes.push(format!(
                    "JSONPath \"{written}\" của JSON Extractor chưa chuyển được"
                ));
                continue;
            };
            let name = clean(name);
            let default = defaults.get(index).map_or("", String::as_str);
            let default = literal(&expand(default, self.found));
            let number: i64 = numbers
                .get(index)
                .and_then(|one| one.parse().ok())
                .unwrap_or(1);
            let source = "pm.response.json()";
            if number == 1 {
                let value = self.after.json_value(source, &steps);
                let value = self.after.as_text(&value);
                self.after.set(&name, &format!("{value} ?? {default}"));
                continue;
            }
            let all = self.after.json_all(source, &steps);
            let text = self.after.as_text("$");
            let code = keep(&name, number, &default, &text);
            self.after
                .line(block(&format!("const found = {all};\n{code}")));
        }
    }

    fn regex_extractor(&mut self, node: &Node) {
        let name = clean(&prop(node.element, "RegexExtractor.refname"));
        let pattern = self.text(node, "RegexExtractor.regex");
        let template = self.text(node, "RegexExtractor.template");
        let default = literal(&self.text(node, "RegexExtractor.default"));
        let number = prop(node.element, "RegexExtractor.match_number")
            .trim()
            .parse()
            .unwrap_or(1);
        let template = if template.is_empty() {
            "$1$".to_owned()
        } else {
            template
        };
        let text = if template == "$1$" {
            "$[1]".to_owned()
        } else {
            let mut parts = vec![];
            let mut rest = template.as_str();
            while let Some((before, after)) = rest.split_once('$') {
                let Some((group, after)) = after.split_once('$') else {
                    break;
                };
                if !before.is_empty() {
                    parts.push(quoted(before));
                }
                parts.push(format!("$[{}]", group.parse::<u8>().unwrap_or(0)));
                rest = after;
            }
            if !rest.is_empty() {
                parts.push(quoted(rest));
            }
            parts.join(" + ")
        };
        let from = source(&prop(node.element, "RegexExtractor.useHeaders"));
        let code = keep(&name, number, &default, &text);
        self.after.line(block(&format!(
            "const found = [...{from}.matchAll({})];\n{code}",
            regex(&pattern, "g")
        )));
    }

    fn boundary_extractor(&mut self, node: &Node) {
        let name = clean(&prop(node.element, "BoundaryExtractor.refname"));
        let left = literal(&self.text(node, "BoundaryExtractor.lboundary"));
        let right = literal(&self.text(node, "BoundaryExtractor.rboundary"));
        let default = literal(&self.text(node, "BoundaryExtractor.default"));
        let number = prop(node.element, "BoundaryExtractor.match_number")
            .trim()
            .parse()
            .unwrap_or(1);
        let from = source(&prop(node.element, "BoundaryExtractor.useHeaders"));
        let code = keep(&name, number, &default, "$");
        self.after.line(block(&format!(
            "const found = {from}\n  .split({left})\n  .slice(1)\n  .filter((part) => part.includes({right}))\n  \
             .map((part) => part.slice(0, part.indexOf({right})));\n{code}"
        )));
    }

    fn xpath_extractor(&mut self, node: &Node) {
        let name = clean(&prop(node.element, "XPathExtractor.refname"));
        let query = self.text(node, "XPathExtractor.xpathQuery");
        let default = literal(&self.text(node, "XPathExtractor.default"));
        let Some(path) = paths::xpath(&query) else {
            self.notes.push(format!(
                "XPath \"{query}\" của XPath Extractor chưa chuyển được"
            ));
            return;
        };
        let value = self.after.xpath(BODY, &path);
        self.after.set(&name, &format!("{value} ?? {default}"));
    }

    fn html_extractor(&mut self, node: &Node) {
        let name = clean(&prop(node.element, "HtmlExtractor.refname"));
        let selector = literal(&self.text(node, "HtmlExtractor.expr"));
        let attribute = self.text(node, "HtmlExtractor.attribute");
        let default = literal(&self.text(node, "HtmlExtractor.default"));
        let number: i64 = prop(node.element, "HtmlExtractor.match_number")
            .trim()
            .parse()
            .unwrap_or(1);
        let read = match attribute.as_str() {
            "" => "$(element).text()".to_owned(),
            attribute => format!("$(element).attr({})", literal(attribute)),
        };
        let code = keep(&name, number, &default, "$");
        self.after.line(block(&format!(
            "const $ = require('cheerio').load({BODY});\nconst found = $({selector})\n  .toArray()\n  \
             .map((element) => {read});\n{code}"
        )));
    }

    pub fn assertion(&mut self, node: &Node) {
        let name = node.name();
        let title = |default: String| {
            let is_given = !name.is_empty() && !name.ends_with("Assertion");
            if is_given { name.to_owned() } else { default }
        };
        match node.kind() {
            "ResponseAssertion" => self.response_assertion(node, &title),
            "JSONPathAssertion" => self.json_assertion(node, &title),
            "DurationAssertion" => {
                let limit = self.text(node, "DurationAssertion.duration");
                if limit.parse::<u64>().is_ok() {
                    self.after.test(
                        &title(format!("Trả lời trong {limit} ms")),
                        &format!("pm.expect(pm.response.responseTime).to.be.at.most({limit});"),
                    );
                }
            }
            "SizeAssertion" => {
                let size = self.text(node, "SizeAssertion.size");
                if size.parse::<u64>().is_err() {
                    return;
                }
                let (check, words) = match prop(node.element, "SizeAssertion.operator").trim() {
                    "2" => ("not.equal", "khác"),
                    "3" => ("be.above", "trên"),
                    "4" => ("be.below", "dưới"),
                    "5" => ("be.at.least", "ít nhất"),
                    "6" => ("be.at.most", "nhiều nhất"),
                    _ => ("equal", "đúng"),
                };
                let part = match prop(node.element, "Assertion.test_field").as_str() {
                    "SizeAssertion.response_body" => "pm.response.size().body",
                    _ => "pm.response.size().total",
                };
                self.after.test(
                    &title(format!("Response {words} {size} byte")),
                    &format!("pm.expect({part}).to.{check}({size});"),
                );
            }
            "XPathAssertion" => {
                let query = self.text(node, "XPath.xpath");
                let Some(path) = paths::xpath(&query) else {
                    self.notes
                        .push(format!("XPath \"{query}\" chưa chuyển được"));
                    return;
                };
                let value = self.after.xpath(BODY, &path);
                let not = if flag(node.element, "XPath.negate") {
                    "not."
                } else {
                    ""
                };
                let check = match (&path.result, &path.compare) {
                    (paths::XPathResult::Values, None) => {
                        format!("pm.expect({value}).to.{not}exist;")
                    }
                    _ => format!("pm.expect(Boolean({value})).to.{not}be.true;"),
                };
                self.after.test(&title(format!("Có {query}")), &check);
            }
            "XMLAssertion" => {
                let Some(path) = paths::xpath("/*") else {
                    return;
                };
                let value = self.after.xpath(BODY, &path);
                self.after.test(
                    &title("Response là XML đúng cú pháp".into()),
                    &format!("pm.expect({value}).to.not.be.undefined;"),
                );
            }
            "JSR223Assertion" | "BeanShellAssertion" => self.code(node, true),
            kind => self
                .notes
                .push(format!("assertion {kind} chưa chuyển được")),
        }
    }

    fn response_assertion(&mut self, node: &Node, title: &dyn Fn(String) -> String) {
        let element = node.element;
        let kind: u32 = prop(element, "Assertion.test_type")
            .trim()
            .parse()
            .unwrap_or(2);
        let patterns: Vec<String> = items(element, "", "Asserion.test_strings")
            .into_iter()
            .map(|one| expand(&one.text(), self.found))
            .collect();
        if patterns.is_empty() {
            return;
        }
        let (value, what) = match prop(element, "Assertion.test_field").as_str() {
            "Assertion.response_code" => ("String(pm.response.code)", "Mã trạng thái"),
            "Assertion.response_message" => ("pm.response.status", "Câu trạng thái"),
            "Assertion.response_headers" => ("pm.response.headers.toString()", "Header"),
            "Assertion.request_data" => ("(pm.request.body?.raw ?? '')", "Body đã gửi"),
            "Assertion.request_headers" => ("pm.request.headers.toString()", "Header đã gửi"),
            "Assertion.sample_url" => ("pm.request.url.toString()", "Địa chỉ"),
            "Assertion.sample_label" => return,
            _ => (BODY, "Body"),
        };
        let negated = kind & 4 != 0;
        let not = if negated { "not." } else { "" };
        let is_any = kind & 32 != 0;
        let (verb, check): (&str, Comparison) = if kind & 8 != 0 {
            ("là", |p| {
                (
                    format!("to.{{not}}eql({})", literal(p)),
                    format!("value === {}", literal(p)),
                )
            })
        } else if kind & 16 != 0 {
            ("chứa", |p| {
                (
                    format!("to.{{not}}include({})", literal(p)),
                    format!("value.includes({})", literal(p)),
                )
            })
        } else if kind & 1 != 0 {
            ("khớp", |p| {
                let (pattern, flags) = java_regex(p);
                let whole = regex_with_flags(&format!("^(?:{pattern})$"), &flags);
                (
                    format!("to.{{not}}match({whole})"),
                    format!("{whole}.test(value)"),
                )
            })
        } else {
            ("chứa", |p| {
                let pattern = regex(p, "");
                (
                    format!("to.{{not}}match({pattern})"),
                    format!("{pattern}.test(value)"),
                )
            })
        };
        let shown: Vec<&str> = patterns.iter().map(String::as_str).collect();
        let joined = shown.join(if is_any { " hoặc " } else { " và " });
        let name = title(format!(
            "{what} {}{verb} {}",
            if negated { "không " } else { "" },
            crate::legacy::short(&joined)
        ));
        let body = if is_any {
            let tests: Vec<String> = patterns
                .iter()
                .map(|pattern| {
                    let test = check(pattern).1;
                    if negated { format!("!({test})") } else { test }
                })
                .collect();
            format!(
                "const value = {value};\n  pm.expect({}).to.be.true;",
                tests.join(" || ")
            )
        } else {
            let lines: Vec<String> = patterns
                .iter()
                .map(|pattern| {
                    let chain = check(pattern).0.replace("{not}", not);
                    format!("pm.expect({value}).{chain};")
                })
                .collect();
            lines.join("\n  ")
        };
        self.after.test(&name, &body);
    }

    fn json_assertion(&mut self, node: &Node, title: &dyn Fn(String) -> String) {
        let element = node.element;
        let path = self.text(node, "JSON_PATH");
        let Some(steps) = paths::json_path(&path) else {
            self.notes.push(format!(
                "JSONPath \"{path}\" của JSON Assertion chưa chuyển được"
            ));
            return;
        };
        let invert = flag(element, "INVERT");
        let not = if invert { "not." } else { "" };
        let source = "pm.response.json()";
        if !flag(element, "JSONVALIDATION") {
            let all = self.after.json_all(source, &steps);
            let (words, check) = match invert {
                true => ("Không có", format!("pm.expect({all}).to.be.empty;")),
                false => ("Có", format!("pm.expect({all}).to.not.be.empty;")),
            };
            self.after.test(&title(format!("{words} {path}")), &check);
            return;
        }
        let value = self.after.json_value(source, &steps);
        let expected = self.text(node, "EXPECTED_VALUE");
        let (words, check) = if flag(element, "EXPECT_NULL") {
            (
                "null".to_owned(),
                format!("pm.expect({value}).to.{not}be.null;"),
            )
        } else {
            let value = self.after.as_text(&value);
            // Thiếu `ISREGEX` thì JMeter coi là biểu thức chính quy.
            let is_regex = prop(element, "ISREGEX").trim() != "false";
            let check = if is_regex
                && expected.contains(['\\', '^', '$', '.', '*', '+', '?', '(', '[', '|'])
            {
                let (pattern, flags) = java_regex(&expected);
                let whole = regex_with_flags(&format!("^(?:{pattern})$"), &flags);
                format!("pm.expect({value}).to.{not}match({whole});")
            } else {
                format!("pm.expect({value}).to.{not}eql({});", literal(&expected))
            };
            (crate::legacy::short(&expected), check)
        };
        let is = if invert { "không là" } else { "là" };
        self.after
            .test(&title(format!("{path} {is} {words}")), &check);
    }

    /// Script JSR223, BeanShell: dịch được thì dịch, không thì giữ lại trong mô tả.
    pub fn code(&mut self, node: &Node, after: bool) {
        let element = node.element;
        let code = [
            "script",
            "BeanShellPostProcessor.query",
            "BeanShellPreProcessor.query",
            "BeanShellAssertion.query",
            "BeanShellSampler.query",
        ]
        .iter()
        .map(|name| prop(element, name))
        .find(|code| !code.trim().is_empty());
        let Some(code) = code else {
            let file = prop(element, "filename");
            if !file.trim().is_empty() {
                self.notes.push(format!(
                    "script nằm trong file {file} nên không chuyển được"
                ));
            }
            return;
        };
        let language = prop(element, "scriptLanguage").to_ascii_lowercase();
        let is_javascript =
            ["javascript", "ecmascript", "js", "nashorn"].contains(&language.as_str());
        let translated = is_javascript
            .then(|| jsr::translate(&code, after))
            .flatten();
        match translated {
            Some(code) => {
                let script = if after {
                    &mut *self.after
                } else {
                    &mut *self.before
                };
                script.line(block(&code));
            }
            None => {
                let language = match language.as_str() {
                    "" if node.kind().starts_with("BeanShell") => "java".to_owned(),
                    "" => "groovy".to_owned(),
                    language => language.to_owned(),
                };
                let kind = node.kind();
                self.notes.push(format!(
                    "{kind} \"{}\" không chuyển được, code nằm trong mô tả",
                    node.name()
                ));
                self.kept.push(format!(
                    "{kind} \"{}\":\n\n```{language}\n{}\n```",
                    node.name(),
                    code.trim()
                ));
            }
        }
    }
}

fn regex_with_flags(pattern: &str, flags: &str) -> String {
    if flags.is_empty() {
        format!("new RegExp({})", literal(pattern))
    } else {
        format!("new RegExp({}, '{flags}')", literal(pattern))
    }
}
