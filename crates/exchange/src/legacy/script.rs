//! Write `pm` scripts in place of the old tool's assertions, property transfers and extractors.

use std::collections::BTreeSet;

use serde_json::Value;

use super::paths::{JsonStep, XPath, XPathResult};

/// The value as text, as the old tool compares it.
const AS_TEXT: &str =
    "const asText = (value) => (typeof value === 'string' ? value : JSON.stringify(value));";

/// A non-JSON response counts as nothing found, so the rest of the script still runs.
const READ_JSON: &str = "function readJson() {
  try {
    return pm.response.json();
  } catch {
    return undefined;
  }
}";

const JSON_PATH: &str = "function jsonPath(root, steps) {
  let found = [root];
  for (const [kind, name, test, want] of steps) {
    const next = [];
    const visit = (node) => {
      if (node === null || typeof node !== 'object') return;
      if (kind === 'key' && Array.isArray(node) && name < 0) next.push(node[node.length + name]);
      else if ((kind === 'key' || kind === 'deep') && Object.hasOwn(node, name)) next.push(node[name]);
      if (kind === 'deep') Object.values(node).forEach(visit);
      if (kind === 'all') next.push(...Object.values(node));
      if (kind === 'where') {
        for (const item of Object.values(node)) {
          if (item === null || typeof item !== 'object' || !Object.hasOwn(item, name)) continue;
          if (test === undefined || (String(item[name]) === want) === (test === '==')) next.push(item);
        }
      }
    };
    found.forEach(visit);
    found = next;
  }
  return found;
}";

const XPATH: &str = "// Simple XPath lookup that ignores namespace prefixes.
function xpathNodes(text, steps) {
  const local = (name) => name.replace(/^[^:]*:/, '');
  let tree;
  if (/^\\s*[\\[{]/.test(text)) {
    // SoapUI turns JSON into XML before searching: the root is Response, array elements are named e.
    const asXml = (value) => {
      if (Array.isArray(value)) return { e: value.map(asXml) };
      if (value === null || typeof value !== 'object') return String(value ?? '');
      return Object.fromEntries(Object.entries(value).map(([key, one]) => [key, [asXml(one)]]));
    };
    try {
      tree = { Response: asXml(JSON.parse(text)) };
    } catch {}
  } else {
    require('xml2js').parseString(
      text,
      { explicitArray: true, tagNameProcessors: [local], attrNameProcessors: [local] },
      (error, result) => {
        tree = error ? undefined : result;
      },
    );
  }
  const root = Object.fromEntries(Object.entries(tree ?? {}).map(([name, node]) => [name, [node]]));
  const children = (node, name) =>
    node === null || typeof node !== 'object'
      ? []
      : Object.entries(node)
          .filter(([key]) => key !== '$' && key !== '_' && (name === '*' || key === name))
          .flatMap(([, list]) => list);
  const textOf = (node) => (typeof node === 'string' ? node : (node?._ ?? '')).trim();
  const below = (node) => [node, ...children(node, '*').flatMap(below)];
  const passes = (test) => (node) => {
    if (test[0] === '.') return textOf(node) === test[1];
    if (test[0].startsWith('@')) return node?.$?.[test[0].slice(1)] === test[1];
    return children(node, test[0]).some((child) => textOf(child) === test[1]);
  };
  let found = [root];
  for (const [axis, name, ...tests] of steps) {
    if (axis === '@') return found.map((node) => node?.$?.[name]).filter((value) => value !== undefined);
    const from = axis === '//' ? found.flatMap(below) : found;
    found = from.flatMap((node) =>
      tests.reduce(
        (list, test) => (typeof test === 'number' ? list.slice(test - 1, test) : list.filter(passes(test))),
        children(node, name),
      ),
    );
  }
  return found;
}

function xpath(text, steps) {
  return xpathNodes(text, steps).map((node) =>
    (typeof node === 'string' ? node : (node?._ ?? '')).trim(),
  );
}";

/// `*` in an expected value matches any run of characters, line breaks included.
const WILDCARD: &str = "const wildcard = (pattern) => {
  const parts = String(pattern).split('*').map((part) => part.replace(/[.*+?^${}()|[\\]\\\\]/g, '\\\\$&'));
  return new RegExp(`^${parts.join('[\\\\s\\\\S]*')}$`);
};";

/// Compare two XML fragments by tags and text, ignoring prefixes, attributes and line breaks.
const SHAPE: &str = "function shape(node) {
  if (typeof node !== 'object' || node === null) return String(node ?? '').trim();
  const parts = Object.entries(node).filter(([key, value]) => key !== '$' && !(key === '_' && value.trim() === ''));
  if (parts.length === 1 && parts[0][0] === '_') return parts[0][1].trim();
  return Object.fromEntries(parts.map(([key, value]) => [key, Array.isArray(value) ? value.map(shape) : value.trim()]));
}";

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Helper {
    AsText,
    ReadJson,
    JsonPath,
    XPath,
    Shape,
    Wildcard,
}

/// A script being written, with the helper functions it needs.
#[derive(Default)]
pub struct Script {
    helpers: BTreeSet<Helper>,
    lines: Vec<String>,
}

/// Text into a JavaScript expression. `{{variables}}` are replaced at run time.
pub fn literal(text: &str) -> String {
    let quoted = Value::String(text.to_owned()).to_string();
    if text.contains("{{") {
        format!("pm.variables.replaceIn({quoted})")
    } else {
        quoted
    }
}

impl Script {
    pub fn line(&mut self, code: impl Into<String>) {
        self.lines.push(code.into());
    }

    pub fn test(&mut self, name: &str, body: &str) {
        let name = Value::String(name.to_owned()).to_string();
        self.line(format!("pm.test({name}, () => {{\n  {body}\n}});"));
    }

    /// Set a variable for later requests, even when requests are sent one by one.
    pub fn set(&mut self, name: &str, value: &str) {
        let name = Value::String(name.to_owned()).to_string();
        self.line(format!("pm.collectionVariables.set({name}, {value});"));
    }

    pub fn as_text(&mut self, value: &str) -> String {
        self.helpers.insert(Helper::AsText);
        format!("asText({value})")
    }

    /// The source for `json_value` and `json_all` when the response may not be JSON.
    pub fn read_json(&mut self) -> &'static str {
        self.helpers.insert(Helper::ReadJson);
        "readJson()"
    }

    pub fn wildcard(&mut self, pattern: &str) -> String {
        self.helpers.insert(Helper::Wildcard);
        format!("wildcard({pattern})")
    }

    /// The first value at the path in `source`, `undefined` when absent.
    pub fn json_value(&mut self, source: &str, steps: &[JsonStep]) -> String {
        let is_plain = steps
            .iter()
            .all(|step| matches!(step, JsonStep::Key(_) | JsonStep::Index(0..)));
        if !is_plain {
            return format!("{}[0]", self.json_all(source, steps));
        }
        let mut code = source.to_owned();
        for step in steps {
            match step {
                JsonStep::Key(name) if is_identifier(name) => code += &format!("?.{name}"),
                JsonStep::Key(name) => {
                    code += &format!("?.[{}]", Value::String(name.clone()));
                }
                JsonStep::Index(index) => code += &format!("?.[{index}]"),
                _ => {}
            }
        }
        code
    }

    pub fn json_all(&mut self, source: &str, steps: &[JsonStep]) -> String {
        self.helpers.insert(Helper::JsonPath);
        let steps: Vec<Value> = steps.iter().map(JsonStep::to_json).collect();
        format!("jsonPath({source}, {})", Value::Array(steps))
    }

    /// The expression of an XPath over `source`: text of the first node, node count, or whether any exists.
    pub fn xpath(&mut self, source: &str, path: &XPath) -> String {
        self.helpers.insert(Helper::XPath);
        let found = format!("xpath({source}, {})", path.steps);
        let value = match path.result {
            XPathResult::Values => format!("{found}[0]"),
            XPathResult::Count => format!("{found}.length"),
            XPathResult::Exists => format!("{found}.length > 0"),
        };
        match &path.compare {
            Some((operator, expected @ Value::Number(_))) => {
                format!("Number({value}) {operator} {expected}")
            }
            Some((operator, expected)) => format!("String({value}) {operator} {expected}"),
            None => value,
        }
    }

    /// Two expressions to compare: the first node at the path, and the expected XML.
    pub fn xml_shapes(&mut self, source: &str, path: &XPath, expected: &str) -> (String, String) {
        self.helpers.insert(Helper::XPath);
        self.helpers.insert(Helper::Shape);
        let found = format!("shape(xpathNodes({source}, {})[0])", path.steps);
        let wanted = format!(
            "shape(xpathNodes({}, [[\"/\", \"*\"]])[0])",
            literal(expected)
        );
        (found, wanted)
    }

    pub fn finish(self) -> String {
        if self.lines.is_empty() {
            return String::new();
        }
        let helpers = self.helpers.into_iter().map(|helper| match helper {
            Helper::AsText => AS_TEXT,
            Helper::ReadJson => READ_JSON,
            Helper::JsonPath => JSON_PATH,
            Helper::XPath => XPATH,
            Helper::Shape => SHAPE,
            Helper::Wildcard => WILDCARD,
        });
        let mut parts: Vec<String> = helpers.map(str::to_owned).collect();
        parts.extend(self.lines);
        parts.join("\n\n") + "\n"
    }
}

fn is_identifier(name: &str) -> bool {
    let mut letters = name.chars();
    let starts = letters
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
    starts && letters.all(|c| c.is_ascii_alphanumeric() || c == '_')
}
