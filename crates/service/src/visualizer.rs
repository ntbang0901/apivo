//! The display page a script builds with `pm.visualizer`.
//!
//! The page runs foreign JavaScript, so it is served through the blob door with its own rules: a
//! separate origin that cannot touch the app or make network calls, loading only scripts, CSS,
//! images and fonts over `https:`.

use std::{collections::VecDeque, path::PathBuf, sync::Mutex};

use bytes::Bytes;
use s1post_store::new_id;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ts_rs::TS;

use crate::{ApiError, Blob, ctx::Ctx, route::Route, space::lock};

const HANDLEBARS: &str = include_str!("visualizer/handlebars.min.js");
const SCRIPT: &str = include_str!("visualizer/page.js");
const STYLE: &str = include_str!("visualizer/page.css");

/// Applies to the page in the app and the saved file.
const RULES: &str = "default-src 'none'; script-src 'unsafe-inline' 'unsafe-eval' https:; \
    style-src 'unsafe-inline' https:; img-src https: data: blob:; font-src https: data:; \
    media-src https: data: blob:; base-uri 'none'; form-action 'none'";

/// The policy sent when served in the app. `sandbox` cannot be set with a `meta` tag.
pub(crate) const POLICY: &str = "sandbox allow-scripts; default-src 'none'; \
    script-src 'unsafe-inline' 'unsafe-eval' https:; style-src 'unsafe-inline' https:; \
    img-src https: data: blob:; font-src https: data:; media-src https: data: blob:; \
    base-uri 'none'; form-action 'none'";

/// Older pages are dropped; the UI asks to build again when needed.
const KEPT: usize = 32;
/// Page data can be very large. The two latest pages are always kept, since the pane and its own
/// tab ask at once.
const BUDGET: usize = 128 * 1024 * 1024;

/// Built pages, named by random strings so they cannot be guessed.
#[derive(Default)]
pub(crate) struct Pages(Mutex<VecDeque<(String, Bytes)>>);

impl Pages {
    fn put(&self, page: String) -> String {
        let id = new_id();
        let mut pages = lock(&self.0);
        pages.push_back((id.clone(), page.into()));
        let mut size: usize = pages.iter().map(|(_, page)| page.len()).sum();
        while pages.len() > KEPT || (size > BUDGET && pages.len() > 2) {
            size -= pages.pop_front().map_or(0, |(_, page)| page.len());
        }
        format!("visualizer/{id}")
    }

    fn get(&self, name: &str) -> Option<Bytes> {
        let id = name.strip_prefix("visualizer/")?;
        let pages = lock(&self.0);
        let page = pages.iter().find(|(own, _)| own == id);
        page.map(|(_, page)| page.clone())
    }

    pub fn blob(&self, name: &str) -> Option<Blob> {
        Some(Blob {
            mime: "text/html; charset=utf-8".into(),
            bytes: self.get(name)?,
            policy: POLICY,
        })
    }
}

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("visualizer.page", page),
        Route::new("visualizer.save", save),
        Route::new("visualizer.sample", sample),
    ]
}

/// The app's current colours, so the page does not look out of place.
#[derive(Deserialize, TS)]
struct PageTheme {
    dark: bool,
    background: String,
    surface: String,
    text: String,
    border: String,
    accent: String,
}

/// The page text follows the app language.
#[derive(Deserialize, Serialize, TS)]
struct PageWords {
    title: String,
    error: String,
    blocked: String,
    #[serde(rename = "blockedWhy")]
    #[ts(rename = "blockedWhy")]
    blocked_why: String,
    broken: String,
    /// Precedes the line number of a template error.
    line: String,
}

#[derive(Deserialize, TS)]
struct VisualizerParams {
    template: String,
    data: Value,
    options: Value,
    theme: PageTheme,
    /// For formatting numbers and dates.
    language: String,
    words: PageWords,
}

#[derive(Serialize, TS)]
struct BuiltPage {
    /// The name to ask for through the blob door.
    name: String,
}

async fn page(ctx: Ctx, params: VisualizerParams) -> Result<BuiltPage, ApiError> {
    Ok(BuiltPage {
        name: ctx.app.pages().put(html(&params)),
    })
}

fn html(params: &VisualizerParams) -> String {
    let theme = &params.theme;
    // Colours go straight into CSS, so only accept what can be a colour.
    let color = |value: &str| {
        let plain = |c: char| c.is_ascii_alphanumeric() || " #(),.%/-".contains(c);
        match value.len() <= 64 && value.chars().all(plain) {
            true => value.trim().to_owned(),
            false => "inherit".to_owned(),
        }
    };
    let scheme = if theme.dark { "dark" } else { "light" };
    let colors = format!(
        ":root{{color-scheme:{scheme};--s1-background:{};--s1-surface:{};--s1-text:{};\
         --s1-border:{};--s1-accent:{}}}",
        color(&theme.background),
        color(&theme.surface),
        color(&theme.text),
        color(&theme.border),
        color(&theme.accent),
    );
    // Data sits in a script tag, so nothing in it may close the tag.
    let view = json!({
        "template": params.template,
        "data": params.data,
        "options": params.options,
        "words": params.words,
        "language": params.language,
    })
    .to_string()
    .replace('<', "\\u003c");
    let language = if params.language == "en" { "en" } else { "vi" };
    let title = escaped(&params.words.title);
    format!(
        "<!doctype html>\n<html lang=\"{language}\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta http-equiv=\"Content-Security-Policy\" content=\"{RULES}\">\n\
         <meta name=\"viewport\" content=\"width=device-width\">\n<title>{title}</title>\n\
         <style>{colors}\n{STYLE}</style>\n\
         <script type=\"application/json\" id=\"s1post-view\">{view}</script>\n\
         <script>{HANDLEBARS}</script>\n<script>{SCRIPT}</script>\n</head>\n\
         <body>\n<script>s1postRender()</script>\n</body>\n</html>\n"
    )
}

#[derive(Deserialize, TS)]
struct SaveVisualizer {
    name: String,
    path: PathBuf,
}

/// Writes the page as an HTML file a browser opens.
async fn save(ctx: Ctx, params: SaveVisualizer) -> Result<(), ApiError> {
    let page =
        ctx.app.pages().get(&params.name).ok_or_else(|| {
            ApiError::not_found("this page is no longer in memory; open it again")
        })?;
    let write = move || {
        std::fs::write(&params.path, page).map_err(|error| {
            let path = params.path.display();
            ApiError::refused(format!("could not write {path}: {error}"))
        })
    };
    tokio::task::spawn_blocking(write).await?
}

#[derive(Deserialize, TS)]
struct SampleTable {
    /// `SendReport.id`.
    id: String,
    /// The two column headers when the body is not a list.
    name: String,
    value: String,
}

/// A script building a table that runs right away from the JSON response body, for the user to
/// edit.
async fn sample(ctx: Ctx, params: SampleTable) -> Result<String, ApiError> {
    let body = ctx.response(&params.id)?.body.clone();
    let body = body.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&body);
    let body: Value = serde_json::from_slice(body)
        .map_err(|_| ApiError::refused("a sample table can only be built from a JSON body"))?;
    let is_empty = match &body {
        Value::Object(fields) => fields.is_empty(),
        Value::Array(items) => items.is_empty(),
        _ => true,
    };
    if is_empty {
        return Err(ApiError::refused(
            "the body has no field or element to lay out as a table",
        ));
    }
    Ok(table_of(&body, [&params.name, &params.value]))
}

/// A table with more columns is unreadable; the user adds the columns needed.
const COLUMNS: usize = 8;

fn table_of(body: &Value, headers: [&str; 2]) -> String {
    let rows_at = |value: &Value| {
        value
            .as_array()
            .is_some_and(|items| items.first().is_some_and(Value::is_object))
    };
    let found = match body {
        body if rows_at(body) => Some(("pm.response.json()".to_owned(), body)),
        Value::Object(fields) => fields
            .iter()
            .find(|(_, value)| rows_at(value))
            .map(|(name, value)| (format!("pm.response.json()[{}]", json!(name)), value)),
        _ => None,
    };
    let Some((source, list)) = found else {
        return pairs(headers);
    };
    let items = list.as_array().into_iter().flatten().take(20);
    let mut columns: Vec<&str> = vec![];
    let mut nested = false;
    for item in items {
        for (name, value) in item.as_object().into_iter().flatten() {
            nested |= value.is_object() || value.is_array();
            // Braces in a column header would be read by Handlebars as a placeholder.
            let is_writable = !name.contains([']', '`', '\n', '$', '\\', '{', '}']);
            if is_writable && !columns.contains(&name.as_str()) && columns.len() < COLUMNS {
                columns.push(name);
            }
        }
    }
    let head: String = columns
        .iter()
        .map(|name| format!("<th>{}</th>", escaped(name)))
        .collect();
    let cells: String = columns
        .iter()
        .map(|name| format!("<td>{{{{{}}}}}</td>", segment(name)))
        .collect();
    let rows = if nested {
        format!(
            "// Nested objects and arrays are written as JSON to stay readable.\n\
             const rows = {source}.map((item) =>\n  Object.fromEntries(\n    \
             Object.entries(item).map(([name, value]) => [\n      name,\n      \
             value !== null && typeof value === 'object' ? JSON.stringify(value) : value,\n    \
             ]),\n  ),\n);"
        )
    } else {
        format!("const rows = {source};")
    };
    script(&head, &cells, &rows)
}

/// A body that is not a list: a name and value table.
fn pairs([name, value]: [&str; 2]) -> String {
    let rows = "const rows = Object.entries(pm.response.json()).map(([name, value]) => ({\n  name,\n  \
                value: typeof value === 'object' ? JSON.stringify(value) : value,\n}));";
    script(
        &format!("<th>{}</th><th>{}</th>", escaped(name), escaped(value)),
        "<td>{{name}}</td><td>{{value}}</td>",
        rows,
    )
}

fn script(head: &str, cells: &str, rows: &str) -> String {
    format!(
        "const template = `\n<table>\n  <thead>\n    <tr>{head}</tr>\n  </thead>\n  <tbody>\n    \
         {{{{#each rows}}}}\n    <tr>{cells}</tr>\n    {{{{/each}}}}\n  </tbody>\n</table>\n`;\n\
         {rows}\npm.visualizer.set(template, {{ rows }});\n"
    )
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Names with spaces or punctuation need square brackets in Handlebars.
fn segment(name: &str) -> String {
    let plain = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
        && !matches!(
            name,
            "this" | "else" | "true" | "false" | "null" | "undefined"
        );
    if plain {
        name.to_owned()
    } else {
        format!("[{name}]")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page_of(template: &str, data: Value) -> String {
        html(&VisualizerParams {
            template: template.into(),
            data,
            options: Value::Null,
            theme: PageTheme {
                dark: true,
                background: "#12151b".into(),
                surface: "#1a1e26".into(),
                text: "#e6eaf2".into(),
                border: "</style><script>".into(),
                accent: "rgb(1 2 3 / 50%)".into(),
            },
            language: "vi".into(),
            words: PageWords {
                title: "</title><script>bad()".into(),
                error: "e".into(),
                blocked: "b".into(),
                blocked_why: "w".into(),
                broken: "k".into(),
                line: "l".into(),
            },
        })
    }

    #[test]
    fn nothing_the_script_sends_can_leave_its_tag() {
        let page = page_of(
            "<b></script><!--</b>",
            json!({ "a": "</SCRIPT><script>bad()" }),
        );
        let start = page.find("id=\"s1post-view\">").unwrap();
        let view = &page[start..start + page[start..].find("</script>").unwrap()];
        assert!(
            !view.contains("bad()</") && !view[20..].contains('<'),
            "{view}"
        );
        assert!(page.contains("--s1-border:inherit"));
        assert!(page.contains("--s1-accent:rgb(1 2 3 / 50%)"));
    }

    #[test]
    fn big_pages_do_not_pile_up_in_memory() {
        let pages = Pages::default();
        let page = "x".repeat(BUDGET / 2);
        let names: Vec<_> = (0..4).map(|_| pages.put(page.clone())).collect();
        assert!(pages.get(&names[0]).is_none() && pages.get(&names[1]).is_none());
        assert!(pages.get(&names[2]).is_some() && pages.get(&names[3]).is_some());
    }

    #[test]
    fn the_page_is_cut_off_from_the_app() {
        for rules in [RULES, POLICY] {
            assert!(rules.contains("default-src 'none'"));
            assert!(!rules.contains("connect-src"));
            assert!(rules.contains("form-action 'none'"));
        }
        assert!(POLICY.starts_with("sandbox allow-scripts;"));
        assert!(!POLICY.contains("allow-same-origin") && !POLICY.contains("allow-popups"));
    }

    #[test]
    fn a_sample_table_follows_the_shape_of_the_body() {
        let books = json!({ "total": 1, "items": [{ "id": 1, "tên sách": "a", "tags": [] }] });
        let table_of = |body: &Value| table_of(body, ["Name", "Value"]);
        let script = table_of(&books);
        assert!(script.contains("<th>tên sách</th>"), "{script}");
        assert!(script.contains("<td>{{[tên sách]}}</td>"), "{script}");
        assert!(
            script.contains("pm.response.json()[\"items\"].map("),
            "{script}"
        );
        assert!(table_of(&json!([{ "a": 1 }])).contains("const rows = pm.response.json();"));
        // Braces in a column name would be read by Handlebars as a placeholder.
        let braces = table_of(&json!([{ "{{a}}": 1, "b": 2 }]));
        assert!(!braces.contains("{{a}}"), "{braces}");
        assert!(table_of(&json!({ "a": 1 })).contains("Object.entries(pm.response.json())"));
    }
}
