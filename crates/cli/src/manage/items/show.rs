//! In danh sách và nội dung của collection, folder, request.

use std::fmt::Write;

use anyhow::{Result, bail};
use s1post_store::{Doc, Entry, Kind, RequestDoc, Workspace};
use serde_json::{Value, json};

use super::{
    super::{
        find,
        out::{Out, table},
        space::Space,
        view,
    },
    GROUPS, grpc, id, open, socket,
};
use crate::text::clean;

/// Mọi phần tử nằm trong, theo đúng thứ tự trong cây.
pub(super) fn below<'a>(files: &'a Workspace, entry: &'a Entry) -> Vec<&'a Entry> {
    let mut all = vec![];
    for id in &entry.children {
        if let Ok(child) = files.get(id) {
            all.push(child);
            all.extend(below(files, child));
        }
    }
    all
}

pub(super) fn within(space: &Space, place: Option<&str>) -> Result<Vec<String>> {
    Ok(match place {
        Some(key) => vec![id(space, key, &GROUPS, "collection hay folder")?],
        None => space.files.collections().to_vec(),
    })
}

/// Mục WebSocket và gRPC không có method của HTTP, tên loại đứng vào chỗ đó.
pub fn method(doc: &Doc) -> Option<&str> {
    match doc {
        Doc::Request(doc) => Some(&doc.method),
        Doc::WebSocket(_) => Some("WS"),
        Doc::Grpc(_) => Some("gRPC"),
        _ => None,
    }
}

pub(super) fn list(
    space: &Space,
    out: &Out,
    within: &[String],
    kinds: &[Kind],
    wanted: Option<&str>,
) -> Result<()> {
    let files = &space.files;
    let mut all = vec![];
    let mut rows = vec![];
    for top in within {
        let top = files.get(top)?;
        for entry in below(files, top)
            .into_iter()
            .filter(|one| kinds.contains(&one.kind))
        {
            if wanted.is_some_and(|wanted| {
                !method(&entry.doc).is_some_and(|own| own.eq_ignore_ascii_case(wanted))
            }) {
                continue;
            }
            let mut json = find::view(files, entry);
            let address = find::address(files, &entry.id);
            if let (Some(method), Some(common)) = (method(&entry.doc), entry.doc.common()) {
                let url = view::mask(false).url(common.url);
                json["method"] = json!(method);
                json["url"] = json!(url);
                rows.push(vec![method.to_owned(), address, url]);
            } else {
                rows.push(vec![address]);
            }
            all.push(json);
        }
    }
    if all.is_empty() && !out.json {
        out.note("Không có mục nào");
        return Ok(());
    }
    out.emit(&Value::from(all), || table(&rows))
}

pub(super) fn collections(space: &Space, out: &Out, filter: Option<&str>) -> Result<()> {
    let files = &space.files;
    let wanted = filter.map(find::folded);
    let mut all = vec![];
    let mut rows = vec![["TÊN", "REQUEST", "THƯ MỤC"].map(str::to_owned).to_vec()];
    for id in files.collections() {
        let entry = files.get(id)?;
        if let Some(wanted) = &wanted
            && !find::folded(entry.doc.name()).contains(wanted)
        {
            continue;
        }
        let inside = below(files, entry);
        let requests = inside.iter().filter(|one| one.kind.is_item()).count();
        let mut json = find::view(files, entry);
        json["requests"] = json!(requests);
        all.push(json);
        let folder = entry.path.parent().unwrap_or(&entry.path);
        let folder = find::relative(files, folder);
        rows.push(vec![
            entry.doc.name().to_owned(),
            requests.to_string(),
            folder,
        ]);
    }
    if all.is_empty() && !out.json {
        out.note(match filter {
            Some(_) => "Không có collection nào khớp",
            None => "Chưa có collection nào. Tạo bằng: s1post collection create <TÊN>",
        });
        return Ok(());
    }
    out.emit(&Value::from(all), || table(&rows))
}

/// Cây bên trong một collection hay folder.
fn tree(files: &Workspace, entry: &Entry) -> Vec<Value> {
    let children = entry.children.iter().filter_map(|id| files.get(id).ok());
    let children = children.map(|child| {
        let mut all = find::view(files, child);
        if let Some(method) = method(&child.doc) {
            all["method"] = json!(method);
        }
        if child.kind.has_directory() {
            all["items"] = json!(tree(files, child));
        }
        all
    });
    children.collect()
}

fn outline(files: &Workspace, entry: &Entry, depth: usize, text: &mut String) {
    for child in entry.children.iter().filter_map(|id| files.get(id).ok()) {
        let pad = "  ".repeat(depth);
        let name = clean(child.doc.name());
        // Ghi vào String thì không bao giờ hỏng.
        let _ = match method(&child.doc) {
            Some(method) => writeln!(text, "{pad}{method} {name}"),
            None => writeln!(text, "{pad}{name}/"),
        };
        outline(files, child, depth + 1, text);
    }
}

pub(super) fn group(space: &Space, out: &Out, id: &str) -> Result<()> {
    let files = &space.files;
    let entry = files.get(id)?;
    let mask = view::mask(false);
    let (description, tags, auth, scripts, variables) = match entry.doc.as_ref() {
        Doc::Collection(doc) => (
            &doc.description,
            &doc.tags,
            doc.auth.as_ref(),
            &doc.scripts,
            doc.variables.len(),
        ),
        Doc::Folder(doc) => (
            &doc.description,
            &doc.tags,
            doc.auth.as_ref(),
            &doc.scripts,
            0,
        ),
        _ => bail!("đây không phải collection hay folder"),
    };
    let mut all = find::view(files, entry);
    all["description"] = json!(mask.text(description));
    all["tags"] = json!(tags);
    all["auth"] = view::auth(&mask, auth);
    all["scripts"] = json!({
        "beforeRequest": mask.text(&scripts.before_request),
        "afterResponse": mask.text(&scripts.after_response),
    });
    if entry.kind == Kind::Collection {
        all["variables"] = json!(variables);
    }
    all["items"] = json!(tree(files, entry));
    out.emit(&all, || {
        let mut text = format!("{}\n", clean(&find::address(files, id)));
        if !description.is_empty() {
            text += &format!("{}\n", clean(&mask.text(description)));
        }
        if let Some(auth) = auth {
            text += &format!("Xác thực: {}\n", clean(&auth.kind));
        }
        outline(files, entry, 1, &mut text);
        text
    })
}

pub(super) fn get_request(space: &Space, out: &Out, id: &str, show: bool) -> Result<()> {
    let entry = space.files.get(id)?;
    let mask = view::mask(show);
    let doc = match open(space, id)?.0 {
        Doc::Request(doc) => doc,
        Doc::WebSocket(doc) => return socket::get(space, out, entry, &doc, &mask),
        Doc::Grpc(doc) => return grpc::get(space, out, entry, &doc, &mask),
        _ => bail!("đây không phải request"),
    };
    let mut all = find::view(&space.files, entry);
    if let Value::Object(all) = &mut all {
        all.extend(view::request(&mask, &doc));
    }
    out.emit(&all, || describe(&space.files, entry, &doc, &mask))
}

fn describe(
    files: &Workspace,
    entry: &Entry,
    doc: &RequestDoc,
    mask: &s1post_runner::Redactor,
) -> String {
    let all = view::request(mask, doc);
    let mut text = format!(
        "{}\n{} {}\n",
        clean(&find::address(files, &entry.id)),
        clean(&doc.method),
        clean(all["url"].as_str().unwrap_or_default())
    );
    let mut section = |title: &str, rows: &Value| {
        let rows: Vec<Vec<String>> = rows
            .as_array()
            .into_iter()
            .flatten()
            .map(|row| {
                let cell = |key: &str| row[key].as_str().unwrap_or_default().to_owned();
                let off = if row["enabled"] == false {
                    "(đang tắt)"
                } else {
                    ""
                };
                vec![format!("  {}", cell("name")), cell("value"), off.to_owned()]
            })
            .collect();
        if !rows.is_empty() {
            text += &format!("{title}:\n{}", table(&rows));
        }
    };
    section("Param", &all["params"]);
    section("Path param", &all["pathParams"]);
    section("Header", &all["headers"]);
    section("Form", &form_rows(&all["body"]));
    if let Some(auth) = &doc.auth {
        text += &format!("Xác thực: {}\n", clean(&auth.kind));
    }
    let body = &all["body"];
    for key in ["text", "query", "file"] {
        if let Some(value) = body[key].as_str().filter(|value| !value.is_empty()) {
            let kind = body["type"].as_str().unwrap_or_default();
            text += &format!("Body ({kind}):\n{}\n", clean(value));
        }
    }
    for (key, title) in [
        ("variables", "Biến GraphQL"),
        ("operationName", "Thao tác được gửi"),
    ] {
        if let Some(value) = body[key].as_str().filter(|value| !value.is_empty()) {
            text += &format!("{title}:\n{}\n", clean(value));
        }
    }
    for (title, script) in [
        ("Script trước khi gửi", &doc.scripts.before_request),
        ("Script sau response", &doc.scripts.after_response),
    ] {
        if !script.is_empty() {
            text += &format!("{title}:\n{}\n", clean(&mask.text(script)));
        }
    }
    if !doc.description.is_empty() {
        text += &format!("Ghi chú:\n{}\n", clean(&mask.text(&doc.description)));
    }
    if !doc.examples.is_empty() {
        let names: Vec<_> = doc.examples.iter().map(|one| one.name.as_str()).collect();
        text += &format!("Ví dụ: {}\n", clean(&names.join(", ")));
    }
    text
}

/// Form và multipart cùng in thành một bảng; ô file ghi đường dẫn sau dấu "@".
fn form_rows(body: &Value) -> Value {
    let Some(parts) = body["parts"].as_array() else {
        return body["form"].clone();
    };
    let rows = parts.iter().map(|part| {
        let files = part["files"].as_array().into_iter().flatten();
        let files: Vec<_> = files
            .filter_map(Value::as_str)
            .map(|path| format!("@{path}"))
            .collect();
        let value = part["value"].as_str().map(str::to_owned);
        json!({
            "name": part["name"],
            "value": value.unwrap_or_else(|| files.join(" ")),
            "enabled": part["enabled"],
        })
    });
    rows.collect()
}
