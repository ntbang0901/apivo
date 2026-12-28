//! JMeter extractors: take part of a response and store it in a variable.

use super::{BODY, Checks, block, quoted, set};
use crate::{
    jmeter::{
        functions::expand,
        plan::{Node, prop},
    },
    legacy::{paths, regex, script::literal, variables::clean},
};

/// The part of the response the extractor reads.
fn source(field: &str) -> &'static str {
    match field {
        "true" => "pm.response.headers.toString()",
        "URL" => "pm.request.url.toString()",
        "code" => "String(pm.response.code)",
        "message_body" | "message" => "pm.response.status",
        _ => BODY,
    }
}

/// `1` is the first match, `0` a random one, a negative number every match.
fn picked(number: i64) -> Option<String> {
    match number {
        0 => Some("found[Math.floor(Math.random() * found.length)]".into()),
        number @ 1.. => Some(format!("found[{}]", number - 1)),
        _ => None,
    }
}

/// Set variables from the `found` list, turning each element into text with `text`.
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
                .push(format!("post-processor {kind} could not be converted")),
        }
    }

    fn json_extractor(&mut self, node: &Node) {
        let list = |name: &str| -> Vec<String> {
            let found = prop(node.element, name);
            found.split(';').map(|one| one.trim().to_owned()).collect()
        };
        // Old plugin versions use other names.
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
                    "JSONPath \"{written}\" of JSON Extractor could not be converted"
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
            let source = self.after.read_json();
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
            regex::anywhere(&pattern, "g")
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
                "XPath \"{query}\" of XPath Extractor could not be converted"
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
}
