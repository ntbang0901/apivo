use s1post_store::{BodyDoc, BodyKind, Field, RequestDoc};
use serde_json::Value;

use super::post;
use crate::foreign::{self, field_of, list_of};

/// Headers the browser adds itself: sent again from the app they are wrong or redundant.
const BROWSER_HEADERS: [&str; 16] = [
    "accept-encoding",
    "accept-language",
    "cache-control",
    "connection",
    "content-length",
    "dnt",
    "host",
    "if-modified-since",
    "if-none-match",
    "origin",
    "pragma",
    "priority",
    "referer",
    "te",
    "upgrade-insecure-requests",
    "user-agent",
];

const STATIC_KINDS: [&str; 6] = ["image", "stylesheet", "font", "script", "media", "manifest"];

const STATIC_ENDINGS: [&str; 17] = [
    ".js", ".mjs", ".css", ".png", ".jpg", ".jpeg", ".gif", ".webp", ".avif", ".svg", ".ico",
    ".woff", ".woff2", ".ttf", ".otf", ".eot", ".map",
];

/// Not API calls: page assets, and the `OPTIONS` calls the browser sends for CORS.
pub(super) fn is_static(entry: &Value, url: &str) -> bool {
    let request = &entry["request"];
    let is_preflight = field_of(request, "method").eq_ignore_ascii_case("OPTIONS")
        && list_of(request, "headers").iter().any(|header| {
            field_of(header, "name").eq_ignore_ascii_case("access-control-request-method")
        });
    if is_preflight {
        return true;
    }
    match field_of(entry, "_resourceType").as_str() {
        "xhr" | "fetch" => return false,
        kind if STATIC_KINDS.contains(&kind) => return true,
        _ => {}
    }
    let mime = field_of(&entry["response"]["content"], "mimeType").to_ascii_lowercase();
    let is_asset = ["image/", "font/", "audio/", "video/", "text/css"]
        .iter()
        .any(|start| mime.starts_with(start))
        || mime.contains("javascript")
        || mime.contains("font-");
    let path = url.split(['?', '#']).next().unwrap_or_default();
    let path = path.to_ascii_lowercase();
    is_asset || STATIC_ENDINGS.iter().any(|end| path.ends_with(end))
}

pub(super) fn host(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    host.rsplit('@').next().unwrap_or_default().to_owned()
}

/// The request of one entry, and a note when something could not be kept.
pub(super) fn request(request: &Value, url: &str) -> (RequestDoc, Option<&'static str>) {
    let method = field_of(request, "method");
    let url = url.split('#').next().unwrap_or_default();
    let mut doc = foreign::request_to("", &method, url);
    doc.headers = list_of(request, "headers")
        .iter()
        .map(|header| (field_of(header, "name"), field_of(header, "value")))
        .filter(|(name, _)| {
            let lower = name.to_ascii_lowercase();
            !name.is_empty()
                && !name.starts_with(':')
                && !lower.starts_with("sec-")
                && !BROWSER_HEADERS.contains(&lower.as_str())
        })
        .map(|(name, value)| Field::new(name, value))
        .collect();
    let lost = request
        .get("postData")
        .and_then(|data| post::read(data, &mut doc));
    doc.name = name(&doc);
    (doc, lost)
}

/// A path short enough to read in the tree. The method already shows next to the name. All GraphQL queries go
/// to one address, so the query name is needed to tell them apart.
fn name(doc: &RequestDoc) -> String {
    let rest = doc.url.split_once("://").map_or("", |(_, rest)| rest);
    let path = rest.find('/').map_or("/", |at| &rest[at..]);
    let mut name: String = path.chars().take(80).collect();
    if name.chars().count() == 80 {
        name.push('…');
    }
    if doc.body.kind == BodyKind::GraphQl
        && let Some(operation) = operation(&doc.body)
    {
        name = format!("{operation} · {name}");
    }
    name
}

fn operation(body: &BodyDoc) -> Option<String> {
    if !body.operation_name.is_empty() {
        return Some(body.operation_name.clone());
    }
    let mut words = body.query.split_whitespace();
    words.find(|word| ["query", "mutation", "subscription"].contains(word))?;
    let name = words.next()?.split(['(', '{']).next()?;
    (!name.is_empty()).then(|| name.to_owned())
}

/// Two entries identical in everything sent are one request.
pub(super) fn identity(doc: &RequestDoc) -> String {
    let rows = |fields: &[Field]| {
        fields
            .iter()
            .map(|field| format!("{}={:?}", field.name, field.value))
            .collect::<Vec<_>>()
            .join("\u{1}")
    };
    [
        doc.method.clone(),
        doc.url.clone(),
        rows(&doc.params),
        rows(&doc.headers),
        rows(&doc.body.form),
        doc.body.text.clone(),
        doc.body.query.clone(),
        doc.body.variables.clone(),
        format!("{:?}", doc.body.parts),
    ]
    .join("\u{2}")
}
