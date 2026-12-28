//! Insomnia's `{{ _.name }}` and `{% tag … %}` syntax into that of s1post.

use std::collections::HashMap;

use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use s1post_dynamic::expression::{Context, Expression, FUNCTIONS, Outcome, Question, ResponseRef};
use s1post_store::{Doc, EnvironmentDoc, Tree, VariableDoc, id_from};
use serde_json::Value;

use crate::{
    Bundle,
    foreign::{self, each_doc, each_text},
};

struct Reader<'a> {
    /// Name of each request by its ID in Insomnia.
    names: &'a HashMap<String, String>,
    place: &'a str,
    bundle: &'a mut Bundle,
}

pub(super) fn convert(tree: &mut Tree, names: &HashMap<String, String>, bundle: &mut Bundle) {
    each_doc(tree, &mut |place, doc| {
        let mut reader = Reader {
            names,
            place,
            bundle,
        };
        each_text(doc, &mut |text| reader.text(text));
        if let Doc::Request(request) = doc {
            for example in &mut request.examples {
                if let Some(sent) = &mut example.request {
                    reader.text(&mut sent.url);
                }
            }
        }
    });
}

pub(super) fn environment(doc: &mut EnvironmentDoc, bundle: &mut Bundle) {
    variables(&mut doc.variables, &HashMap::new(), &doc.name, bundle);
}

pub(super) fn variables(
    list: &mut [VariableDoc],
    names: &HashMap<String, String>,
    place: &str,
    bundle: &mut Bundle,
) {
    let mut reader = Reader {
        names,
        place,
        bundle,
    };
    for variable in list {
        if let Some(Value::String(text)) = &mut variable.value {
            reader.text(text);
        }
    }
}

/// One argument of a tag: a quoted literal, or a variable name.
#[derive(Debug, PartialEq)]
enum Arg {
    Text(String),
    Variable(String),
}

impl Reader<'_> {
    fn text(&mut self, text: &mut String) {
        if text.contains("{{") {
            *text = foreign::rewrite(text, "{{", "}}", &mut |inside| self.variable(inside));
        }
        if text.contains("{%") {
            *text = foreign::rewrite(text, "{%", "%}", &mut |inside| self.tag(inside));
        }
    }

    fn note(&mut self, text: impl Into<String>) {
        self.bundle.note(self.place, text);
    }

    fn keep(&mut self, written: &str) -> Option<String> {
        self.note(format!(
            "“{}” has no equivalent and was left as text, fix it by hand",
            written.trim()
        ));
        None
    }

    /// What is between `{{ }}`.
    fn variable(&mut self, inside: &str) -> Option<String> {
        let mut parts = inside.split('|').map(str::trim);
        let head = parts.next().unwrap_or_default();
        // Already s1post syntax: `{{$guid}}`, `{{?Code}}`.
        if head.starts_with(['$', '?']) {
            return None;
        }
        let filters: Vec<&str> = parts.collect();
        let known = |filter: &&str| FUNCTIONS.iter().any(|one| one.name == *filter);
        let Some(name) = name_of(head).filter(|_| filters.iter().all(known)) else {
            return self.keep(&format!("{{{{{inside}}}}}"));
        };
        if let Some(item) = name.strip_prefix("vault.") {
            self.note(format!(
                "value {item} is in Insomnia's vault and cannot be read. Store it in the vault under \
                the same name"
            ));
            return Some(format!("{{{{vault:{item}}}}}"));
        }
        let filters: String = filters.iter().map(|one| format!(" | {one}")).collect();
        Some(format!("{{{{{name}{filters}}}}}"))
    }

    /// What is between `{% %}`.
    fn tag(&mut self, inside: &str) -> Option<String> {
        let inside = inside.trim_matches(['-', ' ', '\t', '\n', '\r']);
        let (tag, rest) = inside
            .split_once(char::is_whitespace)
            .unwrap_or((inside, ""));
        let args = arguments(rest);
        let written = format!("{{% {inside} %}}");
        let found = match tag {
            "uuid" => (!matches!(text_at(&args, 0), "v1" | "1")).then(|| "{{$guid}}".to_owned()),
            "now" | "timestamp" => now(&args),
            "prompt" => prompt(&args),
            "faker" => {
                let name = format!("${}", text_at(&args, 0));
                s1post_dynamic::generate(&name).map(|_| format!("{{{{{name}}}}}"))
            }
            "file" => match text_at(&args, 0) {
                "" => None,
                path => Some(format!("{{{{$file({})}}}}", foreign::quote(path))),
            },
            "base64" => base64(&args),
            "hash" => hash(&args),
            "response" => self.response(&args),
            _ => None,
        };
        found.or_else(|| self.keep(&written))
    }

    /// `{% response 'body', 'req_…', 'b64::…::46b', 'never', 60 %}`
    fn response(&mut self, args: &[Arg]) -> Option<String> {
        let id = text_at(args, 1);
        let name = self.names.get(id)?;
        let filter = decoded(text_at(args, 2));
        let path = match text_at(args, 0) {
            // XPath has no equivalent.
            "body" if filter.starts_with('$') => filter,
            "raw" => String::new(),
            "header" if !filter.is_empty() => format!("header:{filter}"),
            _ => return None,
        };
        let resend = match text_at(args, 3) {
            "no-history" => "auto".to_owned(),
            "when-expired" => format!("{}s", text_at(args, 4).parse::<u64>().unwrap_or(60)),
            "always" => "always".to_owned(),
            _ => String::new(),
        };
        foreign::response_ref(name, &id_from(id), &path, &resend)
    }
}

/// `_.api.host`, `_['name with spaces']`, `name` into a variable name. `None` for an expression.
fn name_of(expression: &str) -> Option<String> {
    let expression = expression.strip_prefix('_').map_or(expression, |rest| {
        match rest.starts_with(['.', '[']) {
            true => rest,
            false => expression,
        }
    });
    let mut name = String::new();
    let mut rest = expression;
    while !rest.is_empty() {
        if let Some(inside) = rest.strip_prefix('[') {
            let (key, after) = inside.split_once(']')?;
            let key = key.trim().trim_matches(['\'', '"']);
            if !name.is_empty() {
                name.push('.');
            }
            name.push_str(key);
            rest = after;
        } else {
            let part = rest.strip_prefix('.').unwrap_or(rest);
            let end = part.find(['.', '[']).unwrap_or(part.len());
            let word = &part[..end];
            let is_name = word
                .chars()
                .all(|c| c.is_alphanumeric() || "_-$:".contains(c));
            if word.is_empty() || !is_name {
                return None;
            }
            if !name.is_empty() {
                name.push('.');
            }
            name.push_str(word);
            rest = &part[end..];
        }
    }
    (!name.is_empty() && !name.contains(['{', '}'])).then_some(name)
}

fn arguments(text: &str) -> Vec<Arg> {
    let mut found = vec![];
    let mut letters = text.chars().peekable();
    loop {
        while letters
            .next_if(|c| c.is_whitespace() || *c == ',')
            .is_some()
        {}
        let Some(first) = letters.next() else {
            return found;
        };
        let mut word = String::new();
        if first == '\'' || first == '"' {
            while let Some(letter) = letters.next() {
                match letter {
                    '\\' => word.extend(letters.next()),
                    letter if letter == first => break,
                    letter => word.push(letter),
                }
            }
            found.push(Arg::Text(word));
            continue;
        }
        word.push(first);
        while let Some(letter) = letters.next_if(|c| *c != ',') {
            word.push(letter);
        }
        let word = word.trim();
        let is_literal = word.parse::<f64>().is_ok() || matches!(word, "true" | "false");
        found.push(match name_of(word) {
            Some(name) if !is_literal => Arg::Variable(name),
            _ => Arg::Text(word.to_owned()),
        });
    }
}

fn text_at(args: &[Arg], index: usize) -> &str {
    match args.get(index) {
        Some(Arg::Text(text)) => text,
        _ => "",
    }
}

/// Insomnia wraps a JSONPath filter as `b64::…::46b` so it does not clash with tag syntax.
fn decoded(filter: &str) -> String {
    let inner = filter
        .strip_prefix("b64::")
        .and_then(|rest| rest.strip_suffix("::46b"));
    inner
        .and_then(|encoded| STANDARD.decode(encoded).ok())
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .unwrap_or_else(|| filter.to_owned())
}

fn now(args: &[Arg]) -> Option<String> {
    let format = match text_at(args, 0).to_ascii_lowercase().as_str() {
        "" | "iso-8601" => return Some("{{$isoTimestamp}}".to_owned()),
        "unix" | "seconds" | "s" => return Some("{{$timestamp}}".to_owned()),
        // Seconds then three digits of thousandths make milliseconds.
        "millis" | "ms" => "XSSS".to_owned(),
        "custom" => moment_pattern(text_at(args, 1))?,
        _ => return None,
    };
    Some(format!(
        "{{{{$isoTimestamp | date({})}}}}",
        foreign::quote(&format)
    ))
}

/// A date-fns time pattern into the moment pattern that the `date` function takes.
pub(crate) fn moment_pattern(pattern: &str) -> Option<String> {
    const TOKENS: [(&str, &str); 21] = [
        ("yyyy", "YYYY"),
        ("yy", "YY"),
        ("MM", "MM"),
        ("M", "M"),
        ("dd", "DD"),
        ("d", "D"),
        ("HH", "HH"),
        ("H", "H"),
        ("hh", "hh"),
        ("h", "h"),
        ("mm", "mm"),
        ("m", "m"),
        ("ss", "ss"),
        ("s", "s"),
        ("SSS", "SSS"),
        ("aa", "A"),
        ("a", "A"),
        ("xxx", "Z"),
        ("xx", "ZZ"),
        ("t", "X"),
        ("T", "XSSS"),
    ];
    let mut out = String::new();
    let mut rest = pattern;
    while let Some(first) = rest.chars().next() {
        if let Some(inside) = rest.strip_prefix('\'') {
            let (literal, after) = inside.split_once('\'')?;
            if literal.contains(['Y', 'M', 'D', 'H', 'h', 'm', 's', 'S', 'A', 'a', 'Z', 'X']) {
                return None;
            }
            out.push_str(literal);
            rest = after;
        } else if first.is_ascii_alphabetic() {
            let length = rest.find(|c| c != first).unwrap_or(rest.len());
            let (_, to) = TOKENS.iter().find(|(from, _)| *from == &rest[..length])?;
            out.push_str(to);
            rest = &rest[length..];
        } else {
            out.push(first);
            rest = &rest[first.len_utf8()..];
        }
    }
    Some(out)
}

/// `{% prompt 'Title', 'Label', 'Default', 'key', mask, remember %}`
fn prompt(args: &[Arg]) -> Option<String> {
    let clean = |text: &str| text.replace(['{', '}', '|', '\n'], " ").trim().to_owned();
    let title = clean(text_at(args, 0)).replace('=', " ");
    let masked = if text_at(args, 4) == "true" { "*" } else { "" };
    let default = clean(text_at(args, 2));
    let default = match default.as_str() {
        "" => String::new(),
        default => format!("={default}"),
    };
    let text = format!("?{masked}{title}{default}");
    // Without a title it cannot be asked.
    Expression::parse(&text).map(|_| format!("{{{{{text}}}}}"))
}

/// A literal value is computed now, a variable is left for the app to compute when sending.
fn computed(input: &Arg, calls: &[&str]) -> Option<String> {
    let calls: String = calls.iter().map(|one| format!(" | {one}")).collect();
    match input {
        Arg::Variable(name) => Some(format!("{{{{{name}{calls}}}}}")),
        Arg::Text(text) if text.contains("{{") => {
            // `'{{ _.x }}'`: a literal that is wholly one variable is still a variable.
            let inside = text.trim().strip_prefix("{{")?.strip_suffix("}}")?;
            let name = name_of(inside.trim())?;
            Some(format!("{{{{{name}{calls}}}}}"))
        }
        Arg::Text(text) => {
            let Some(Ok(expression)) = Expression::parse(&format!("value{calls}")) else {
                return None;
            };
            match expression.evaluate(&Literal(text)) {
                Outcome::Value(value) => Some(value),
                Outcome::Missing | Outcome::Failed(_) => None,
            }
        }
    }
}

struct Literal<'a>(&'a str);

impl Context for Literal<'_> {
    fn variable(&self, _: &str) -> Option<String> {
        Some(self.0.to_owned())
    }

    fn answer(&self, _: &Question) -> Option<String> {
        None
    }

    fn file(&self, _: &str) -> Result<Vec<u8>, String> {
        Err(String::new())
    }

    fn response(&self, _: &ResponseRef) -> Result<Option<String>, String> {
        Ok(None)
    }
}

/// `{% base64 'encode', 'normal', value %}`
fn base64(args: &[Arg]) -> Option<String> {
    let input = args.get(2)?;
    let call = match (text_at(args, 0), text_at(args, 1)) {
        ("encode", "normal" | "") => "base64",
        ("encode", "url") => "base64Url",
        ("decode", "normal" | "" | "url") => "unbase64",
        _ => return None,
    };
    if let Arg::Text(text) = input
        && !text.contains("{{")
        && call != "unbase64"
    {
        return Some(match call {
            "base64" => STANDARD.encode(text),
            _ => URL_SAFE_NO_PAD.encode(text),
        });
    }
    computed(input, &[call])
}

/// `{% hash 'sha256', 'hex', value %}`
fn hash(args: &[Arg]) -> Option<String> {
    let algorithm = match text_at(args, 0) {
        one @ ("md5" | "sha1" | "sha256" | "sha512") => one,
        _ => return None,
    };
    let calls: &[&str] = match text_at(args, 1) {
        "base64" => &[algorithm, "base64"],
        _ => &[algorithm],
    };
    computed(args.get(2)?, calls)
}
