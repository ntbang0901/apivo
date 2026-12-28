//! Secrets in bodies: JSON, form, XML, even when unquoted variables keep the body from being valid JSON.

use s1post_store::{BodyKind, RequestDoc};

use super::{
    Variables, hide_params,
    literals::{hide_numbers, hide_quoted},
};
use crate::looks_secret;

/// Values of keys such as `password` become variables.
pub fn hide_body(variables: &mut Variables, request: &mut RequestDoc) {
    let body = &mut request.body;
    match body.kind {
        BodyKind::Form => hide_params(variables, &mut body.form),
        BodyKind::Multipart => {
            for part in &mut body.parts {
                part.value = variables.hide(&part.name, &part.value);
            }
        }
        BodyKind::Json | BodyKind::Xml | BodyKind::Text | BodyKind::Html => {
            if body.text.trim_start().starts_with('<') {
                hide_xml(variables, &mut body.text);
            } else if is_form(&body.text) {
                hide_form(variables, &mut body.text);
            } else {
                let text = hide_quoted(variables, &body.text);
                body.text = hide_numbers(variables, &text);
            }
        }
        _ => {}
    }
}

/// `a=1&b=2` written out in the body.
fn is_form(text: &str) -> bool {
    let is_name = |c: char| c.is_alphanumeric() || "_-.[]%".contains(c);
    text.trim().split('&').all(|pair| {
        pair.split_once('=')
            .is_some_and(|(name, _)| !name.is_empty() && name.chars().all(is_name))
    })
}

fn hide_form(variables: &mut Variables, text: &mut String) {
    let pairs = text
        .trim()
        .split('&')
        .map(|pair| match pair.split_once('=') {
            Some((name, value)) => format!("{name}={}", variables.hide(name, value)),
            None => pair.to_owned(),
        });
    *text = pairs.collect::<Vec<_>>().join("&");
}

/// Text directly inside tags such as `<wsse:Password>` and attributes such as `password="…"`. String-typed params
/// may hold a whole XML fragment, written in CDATA or escaped.
fn hide_xml(variables: &mut Variables, text: &mut String) {
    hide_tags(variables, text, "<", ">");
    if text.contains("&lt;") {
        hide_tags(variables, text, "&lt;", "&gt;");
    }
}

const CDATA: &str = "![CDATA[";

fn hide_tags(variables: &mut Variables, text: &mut String, open: &str, close: &str) {
    let mut from = 0;
    while let Some(at) = text[from..].find(open).map(|at| from + at + open.len()) {
        // Inside CDATA there may be XML again.
        if text[at..].starts_with(CDATA) {
            from = at + CDATA.len();
            continue;
        }
        let Some(end) = text[at..].find(close).map(|end| at + end) else {
            break;
        };
        from = end + close.len();
        let tag = &text[at..end];
        if tag.starts_with(['/', '!', '?']) {
            continue;
        }
        let name = tag.split_whitespace().next().unwrap_or_default();
        let name = name.trim_end_matches('/').rsplit(':').next();
        let name = name.unwrap_or_default().to_owned();
        let closed = tag.ends_with('/');
        // `<add key="name">`: the `key` attribute is a name, not a secret key.
        if tag.contains('=') && !tag.contains(" key=") {
            let changed = hide_quoted(variables, tag);
            from = from + changed.len() - tag.len();
            text.replace_range(at..end, &changed);
        }
        if !closed && looks_secret(&name, "") {
            from = hide_value(variables, text, from, open, &name);
        }
    }
}

/// Hide the text of the element whose start tag ends at `start`. Returns where to resume.
fn hide_value(
    variables: &mut Variables,
    text: &mut String,
    start: usize,
    open: &str,
    name: &str,
) -> usize {
    let wrapped = format!("{open}{CDATA}");
    let rest = &text[start..];
    let (from, end) = match rest.trim_start().strip_prefix(wrapped.as_str()) {
        Some(inside) => (text.len() - inside.len(), inside.find("]]")),
        None => {
            let end = rest.find(open);
            // With child elements the text here is only whitespace.
            let is_leaf = end.is_some_and(|end| rest[end + open.len()..].starts_with('/'));
            (start, end.filter(|_| is_leaf))
        }
    };
    let Some(end) = end.map(|end| from + end) else {
        return start;
    };
    let value = text[from..end].trim();
    if value.starts_with(open) {
        return start;
    }
    // Keep the escaped form, since the variable is substituted straight into the XML.
    let hidden = variables.hide(name, value);
    let written = from + text[from..end].find(value).unwrap_or_default();
    let last = written + value.len();
    text.replace_range(written..last, &hidden);
    written + hidden.len()
}

#[cfg(test)]
mod tests {
    use s1post_store::BodyDoc;

    use super::*;

    fn hidden(kind: BodyKind, text: &str) -> (String, usize) {
        let mut variables = Variables::default();
        let mut request = RequestDoc {
            body: BodyDoc {
                kind,
                text: text.into(),
                ..BodyDoc::default()
            },
            ..RequestDoc::default()
        };
        hide_body(&mut variables, &mut request);
        (request.body.text, variables.list.len())
    }

    #[test]
    fn passwords_inside_bodies_become_variables() {
        let (text, count) = hidden(
            BodyKind::Json,
            "{ \"user\": \"an\", \"a\": [{\"password\": \"Mật\\\"1\"}] }",
        );
        assert_eq!(
            (text.as_str(), count),
            (
                "{ \"user\": \"an\", \"a\": [{\"password\": \"{{password}}\"}] }",
                1
            )
        );
        let (text, count) = hidden(
            BodyKind::Xml,
            "<a><wsse:Password Type=\"x\">p&amp;1</wsse:Password><Password/><token>{{t}}</token><b>p&amp;1</b></a>",
        );
        assert_eq!(
            text,
            "<a><wsse:Password Type=\"x\">{{Password}}</wsse:Password><Password/><token>{{t}}</token><b>p&amp;1</b></a>"
        );
        assert_eq!(count, 1);
    }
}
