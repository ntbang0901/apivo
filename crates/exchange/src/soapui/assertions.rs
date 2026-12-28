//! SoapUI assertions into `pm.test`.

use crate::{
    legacy::{
        regex,
        script::{Script, literal},
        short,
    },
    xml::Element,
};

mod by_path;
mod late;

/// What a request gets from its assertions.
pub struct Checks<'s> {
    pub script: &'s mut Script,
    /// Turns `${…}` into variables.
    pub expand: &'s mut dyn FnMut(&str) -> String,
    pub notes: Vec<String>,
    /// Code that could not be converted, kept in the request description: name and code.
    pub kept: Vec<(String, String)>,
}

const BODY: &str = "pm.response.text()";
/// A `Fault` element with any prefix.
const FAULT: &str = "/<([\\w.-]+:)?Fault[\\s\\/>]/";

impl Checks<'_> {
    pub fn add(&mut self, assertion: &Element) {
        if assertion.value("disabled") == "true" {
            return;
        }
        let kind = assertion.value("type");
        let named = assertion.value("name");
        let field = |name: &str| {
            let found = assertion
                .child("configuration")
                .and_then(|one| one.child(name));
            found.map(|one| one.text()).unwrap_or_default()
        };
        let name = |default: String| {
            if named.is_empty() || named == kind {
                default
            } else {
                named.to_owned()
            }
        };
        match kind {
            "Valid HTTP Status Codes" | "Invalid HTTP Status Codes" => {
                self.status(kind.starts_with("Valid"), &field("codes"), &name);
            }
            "Simple Contains" | "Simple NotContains" => {
                let token = (self.expand)(&field("token"));
                if token.is_empty() {
                    return;
                }
                let not = if kind.ends_with("NotContains") { "not." } else { "" };
                let title = format!(
                    "{} text \"{}\"",
                    if not.is_empty() { "Has" } else { "No" },
                    short(&token)
                );
                let ignores_case = field("ignoreCase") == "true";
                let check = if field("useRegEx") == "true" {
                    // SoapUI's dot also matches line breaks.
                    let flags = if ignores_case { "si" } else { "s" };
                    format!(
                        "pm.expect({BODY}).to.{not}match({});",
                        regex::anywhere(&token, flags)
                    )
                } else if ignores_case {
                    format!(
                        "pm.expect({BODY}.toLowerCase()).to.{not}include({}.toLowerCase());",
                        literal(&token)
                    )
                } else {
                    format!("pm.expect({BODY}).to.{not}include({});", literal(&token))
                };
                self.script.test(&name(title), &check);
            }
            "JsonPath Match" | "JsonPath Existence Match" | "JsonPath Count"
            | "JsonPath RegEx Match" => self.json(kind, &field, &name),
            "XPath Match" => {
                let wildcards = field("allowWildcards") == "true";
                self.xpath(&field("path"), &field("content"), wildcards, &name);
            }
            "Response SLA" | "ResponseSLA" | "Response SLA Assertion" => {
                let limit = (self.expand)(field("SLA").trim());
                let number = match limit.parse::<u64>() {
                    Ok(limit) => limit.to_string(),
                    Err(_) if limit.contains("{{") => format!("Number({})", literal(&limit)),
                    Err(_) => {
                        self.notes
                            .push(format!("Response SLA \"{limit}\" is not a number, so it was skipped"));
                        return;
                    }
                };
                self.script.test(
                    &name(format!("Responds in under {limit} ms")),
                    &format!("pm.expect(pm.response.responseTime).to.be.below({number});"),
                );
            }
            "SOAP Response" => self.script.test(
                &name("Response is a SOAP envelope".into()),
                &format!("pm.expect({BODY}).to.match(/<([\\w.-]+:)?Envelope[\\s>]/);"),
            ),
            "SOAP Fault Assertion" => self.script.test(
                &name("Response is a SOAP Fault".into()),
                &format!("pm.expect({BODY}).to.match({FAULT});"),
            ),
            "Not SOAP Fault Assertion" => self.script.test(
                &name("No SOAP Fault".into()),
                &format!("pm.expect({BODY}).to.not.match({FAULT});"),
            ),
            "HTTP Header Exists" => {
                let header = field("headerName");
                self.script.test(
                    &name(format!("Has header {header}")),
                    &format!("pm.response.to.have.header({});", literal(&header)),
                );
            }
            "HTTP Header Equals" => self.header_equals(&field, &name),
            "GroovyScriptAssertion" => {
                let code = field("scriptText");
                if !code.trim().is_empty() {
                    let title = name("Script Assertion".into());
                    self.notes.push(format!(
                        "the Groovy assertion \"{title}\" could not be converted; the code is in \
                         the description"
                    ));
                    self.kept.push((title, code));
                }
            }
            "Schema Compliance" | "WSDL Schema Compliance" => self.notes.push(
                "schema assertions cannot be converted yet. You can write pm.response.to.have.jsonSchema yourself"
                    .into(),
            ),
            kind => self
                .notes
                .push(format!("assertion of type \"{kind}\" could not be converted")),
        }
    }

    fn status(&mut self, wanted: bool, codes: &str, name: &dyn Fn(String) -> String) {
        let codes = (self.expand)(codes);
        let (list, check) = if codes.contains("{{") {
            let list = format!("{}.split(',').map(Number)", literal(&codes));
            (short(&codes), list)
        } else {
            let codes: Vec<&str> = codes
                .split(|c: char| !c.is_ascii_digit())
                .filter(|code| !code.is_empty())
                .collect();
            (codes.join(", "), format!("[{}]", codes.join(", ")))
        };
        let (title, not) = match wanted {
            true => (format!("Status code is {list}"), ""),
            false => (format!("Status code is not {list}"), "not."),
        };
        self.script.test(
            &name(title),
            &format!("pm.expect(pm.response.code).to.{not}be.oneOf({check});"),
        );
    }

    fn header_equals(&mut self, field: &dyn Fn(&str) -> String, name: &dyn Fn(String) -> String) {
        let header = field("Header").trim().to_owned();
        if header.is_empty() {
            return;
        }
        let expected = (self.expand)(&field("Value"));
        let value = format!(
            "String(pm.response.headers.get({}) ?? '')",
            literal(&header)
        );
        let ignores_case = field("ignoreCase") == "true";
        let check = if field("useRegEx") == "true" {
            let flags = if ignores_case { "i" } else { "" };
            format!(
                "pm.expect({value}).to.match({});",
                regex::anywhere(&expected, flags)
            )
        } else if ignores_case {
            format!(
                "pm.expect({value}.toLowerCase()).to.eql({}.toLowerCase());",
                literal(&expected)
            )
        } else {
            format!("pm.expect({value}).to.eql({});", literal(&expected))
        };
        let title = format!("Header {header} is {}", short(&expected));
        self.script.test(&name(title), &check);
    }
}
