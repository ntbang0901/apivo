//! Trang hiển thị do script dựng bằng `pm.visualizer`.
//!
//! Trang chạy JavaScript lạ nên được phục vụ qua cửa blob với luật riêng: một nguồn riêng không đụng
//! được tới app, không gọi mạng được, chỉ tải script, CSS, ảnh và font qua `https:`.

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

/// Áp cho cả trang trong app lẫn file đã lưu.
const RULES: &str = "default-src 'none'; script-src 'unsafe-inline' 'unsafe-eval' https:; \
    style-src 'unsafe-inline' https:; img-src https: data: blob:; font-src https: data:; \
    media-src https: data: blob:; base-uri 'none'; form-action 'none'";

/// Luật gửi kèm khi phục vụ trong app. `sandbox` không đặt được bằng thẻ `meta`.
pub(crate) const POLICY: &str = "sandbox allow-scripts; default-src 'none'; \
    script-src 'unsafe-inline' 'unsafe-eval' https:; style-src 'unsafe-inline' https:; \
    img-src https: data: blob:; font-src https: data:; media-src https: data: blob:; \
    base-uri 'none'; form-action 'none'";

/// Trang cũ hơn thì bỏ; giao diện xin dựng lại khi cần.
const KEPT: usize = 32;
/// Dữ liệu của trang có thể rất lớn. Hai trang mới nhất luôn được giữ, vì khung và tab riêng xin cùng
/// lúc.
const BUDGET: usize = 128 * 1024 * 1024;

/// Các trang đã dựng, tên là chuỗi ngẫu nhiên nên không đoán được.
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

/// Màu của app đang dùng, để trang không lạc lõng.
#[derive(Deserialize, TS)]
struct PageTheme {
    dark: bool,
    background: String,
    surface: String,
    text: String,
    border: String,
    accent: String,
}

/// Chữ của trang theo ngôn ngữ app đang dùng.
#[derive(Deserialize, Serialize, TS)]
struct PageWords {
    title: String,
    error: String,
    blocked: String,
    #[serde(rename = "blockedWhy")]
    #[ts(rename = "blockedWhy")]
    blocked_why: String,
    broken: String,
    /// Đứng trước số dòng của mẫu bị lỗi.
    line: String,
}

#[derive(Deserialize, TS)]
struct VisualizerParams {
    template: String,
    data: Value,
    options: Value,
    theme: PageTheme,
    /// Để viết số và ngày.
    language: String,
    words: PageWords,
}

#[derive(Serialize, TS)]
struct BuiltPage {
    /// Tên để xin qua cửa blob.
    name: String,
}

async fn page(ctx: Ctx, params: VisualizerParams) -> Result<BuiltPage, ApiError> {
    Ok(BuiltPage {
        name: ctx.app.pages().put(html(&params)),
    })
}

fn html(params: &VisualizerParams) -> String {
    let theme = &params.theme;
    // Màu đi thẳng vào CSS nên chỉ nhận những gì viết được một màu.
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
    // Dữ liệu nằm trong thẻ script, nên không được có chữ nào đóng được thẻ đó.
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

/// Ghi trang thành một file HTML mở được bằng trình duyệt.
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
    /// Tiêu đề hai cột khi body không phải danh sách.
    name: String,
    value: String,
}

/// Script dựng một bảng chạy được ngay từ body JSON của response, để người dùng sửa tiếp.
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

/// Bảng nhiều cột hơn thế này thì đọc không nổi, người dùng tự thêm cột cần.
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
            // Ngoặc nhọn ở tiêu đề cột sẽ bị Handlebars đọc như một chỗ điền.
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

/// Body không phải danh sách: bảng tên và giá trị.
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

/// Tên có khoảng trắng hay dấu câu thì Handlebars cần ngoặc vuông.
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
        // Ngoặc nhọn trong tên cột sẽ bị Handlebars đọc như một chỗ điền.
        let braces = table_of(&json!([{ "{{a}}": 1, "b": 2 }]));
        assert!(!braces.contains("{{a}}"), "{braces}");
        assert!(table_of(&json!({ "a": 1 })).contains("Object.entries(pm.response.json())"));
    }
}
