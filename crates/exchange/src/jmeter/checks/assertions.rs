//! JMeter assertions into `pm.test`.

use super::{BODY, Checks};
use crate::{
    jmeter::{
        functions::expand,
        plan::{Node, flag, items, prop},
    },
    legacy::{paths, regex, script::literal, short},
};

/// For one pattern: a `to.…` chain for `pm.expect`, and a boolean expression over `value`.
type Comparison = fn(&str) -> (String, String);

impl Checks<'_> {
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
                        &title(format!("Responds within {limit} ms")),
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
                    "2" => ("not.equal", "is not"),
                    "3" => ("be.above", "is over"),
                    "4" => ("be.below", "is under"),
                    "5" => ("be.at.least", "is at least"),
                    "6" => ("be.at.most", "is at most"),
                    _ => ("equal", "is exactly"),
                };
                let part = match prop(node.element, "Assertion.test_field").as_str() {
                    "SizeAssertion.response_body" => "pm.response.size().body",
                    _ => "pm.response.size().total",
                };
                self.after.test(
                    &title(format!("Response size in bytes {words} {size}")),
                    &format!("pm.expect({part}).to.{check}({size});"),
                );
            }
            "XPathAssertion" => {
                let query = self.text(node, "XPath.xpath");
                let Some(path) = paths::xpath(&query) else {
                    self.notes
                        .push(format!("XPath \"{query}\" could not be converted"));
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
                self.after.test(&title(format!("Has {query}")), &check);
            }
            "XMLAssertion" => {
                let Some(path) = paths::xpath("/*") else {
                    return;
                };
                let value = self.after.xpath(BODY, &path);
                self.after.test(
                    &title("Response is well-formed XML".into()),
                    &format!("pm.expect({value}).to.not.be.undefined;"),
                );
            }
            "JSR223Assertion" | "BeanShellAssertion" => self.code(node, true),
            kind => self
                .notes
                .push(format!("assertion {kind} could not be converted")),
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
            "Assertion.response_code" => ("String(pm.response.code)", "Status code"),
            "Assertion.response_message" => ("pm.response.status", "Status text"),
            "Assertion.response_headers" => {
                ("pm.response.headers.toString()", "Response headers text")
            }
            "Assertion.request_data" => ("(pm.request.body?.raw ?? '')", "Sent body"),
            "Assertion.request_headers" => ("pm.request.headers.toString()", "Sent headers text"),
            "Assertion.sample_url" => ("pm.request.url.toString()", "URL"),
            "Assertion.sample_label" => return,
            _ => (BODY, "Body"),
        };
        let negated = kind & 4 != 0;
        let not = if negated { "not." } else { "" };
        let is_any = kind & 32 != 0;
        let (verb, check): (&str, Comparison) = if kind & 8 != 0 {
            (if negated { "is not" } else { "is" }, |p| {
                (
                    format!("to.{{not}}eql({})", literal(p)),
                    format!("value === {}", literal(p)),
                )
            })
        } else if kind & 16 != 0 {
            (
                if negated {
                    "does not contain"
                } else {
                    "contains"
                },
                |p| {
                    (
                        format!("to.{{not}}include({})", literal(p)),
                        format!("value.includes({})", literal(p)),
                    )
                },
            )
        } else if kind & 1 != 0 {
            (if negated { "does not match" } else { "matches" }, |p| {
                let whole = regex::whole(p);
                (
                    format!("to.{{not}}match({whole})"),
                    format!("{whole}.test(value)"),
                )
            })
        } else {
            (
                if negated {
                    "does not contain"
                } else {
                    "contains"
                },
                |p| {
                    let pattern = regex::anywhere(p, "");
                    (
                        format!("to.{{not}}match({pattern})"),
                        format!("{pattern}.test(value)"),
                    )
                },
            )
        };
        let shown: Vec<&str> = patterns.iter().map(String::as_str).collect();
        let joined = shown.join(if is_any { " or " } else { " and " });
        let name = title(format!("{what} {verb} {}", short(&joined)));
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
                "JSONPath \"{path}\" of JSON Assertion could not be converted"
            ));
            return;
        };
        let invert = flag(element, "INVERT");
        let not = if invert { "not." } else { "" };
        let source = "pm.response.json()";
        if !flag(element, "JSONVALIDATION") {
            let all = self.after.json_all(source, &steps);
            let (words, check) = match invert {
                true => ("No value at", format!("pm.expect({all}).to.be.empty;")),
                false => ("Has", format!("pm.expect({all}).to.not.be.empty;")),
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
            // Without `ISREGEX` JMeter treats it as a regular expression.
            let is_regex = prop(element, "ISREGEX").trim() != "false";
            let check = if is_regex
                && expected.contains(['\\', '^', '$', '.', '*', '+', '?', '(', '[', '|'])
            {
                let whole = regex::whole(&expected);
                format!("pm.expect({value}).to.{not}match({whole});")
            } else {
                format!("pm.expect({value}).to.{not}eql({});", literal(&expected))
            };
            (short(&expected), check)
        };
        let is = if invert { "is not" } else { "is" };
        self.after
            .test(&title(format!("{path} {is} {words}")), &check);
    }
}
