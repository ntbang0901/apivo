//! `s1post describe`: không có đối số thì tả các lệnh; có thì tả một phần tử thành một đoạn Markdown
//! đủ ngữ cảnh cho coding agent.

use std::{collections::BTreeSet, fmt::Write};

use anyhow::Result;
use s1post_mock::code_endpoints;
use s1post_runner::Redactor;
use s1post_store::{
    DatasetDoc, Doc, Entry, Field, GLOBALS, Kind, MockAnswers, MockDoc, RequestDoc, VariableDoc,
    Workspace,
};
use serde_json::{Value, json};

use super::{find, out::Out, space, view};
use crate::{args::DescribeArgs, output::print, reference};

const WHAT: [Kind; 8] = [
    Kind::Collection,
    Kind::Folder,
    Kind::Request,
    Kind::WebSocket,
    Kind::Grpc,
    Kind::Environment,
    Kind::Dataset,
    Kind::Mock,
];
/// Body ví dụ dài hơn chừng này chỉ lấy phần đầu, để mô tả không lấp mất mọi thứ khác.
const BODY: usize = 4000;

pub fn run(args: &DescribeArgs, chosen: Option<&str>, out: &Out) -> Result<u8> {
    if args.markdown {
        print(reference::markdown().as_bytes())?;
        return Ok(0);
    }
    if args.man {
        print(reference::man().as_bytes())?;
        return Ok(0);
    }
    let Some(place) = &args.place else {
        return commands(out);
    };
    let space = space::open(chosen, Some(place))?;
    let files = &space.files;
    let what = "collection, folder, request, environment, dataset hay mock";
    let entry = match place == GLOBALS {
        true => files.get(GLOBALS)?,
        false => find::item(files, place, &WHAT, what)?,
    };
    let mask = Redactor::new();
    let text = markdown(files, entry, &mask);
    let mut json = find::view(files, entry);
    json["markdown"] = json!(text);
    out.emit(&json, || text.clone())?;
    Ok(0)
}

fn commands(out: &Out) -> Result<u8> {
    let all = reference::commands();
    let json = json!({
        "version": env!("CARGO_PKG_VERSION"),
        "commands": all.iter().filter(|one| !one.group).collect::<Vec<_>>(),
    });
    out.emit(&json, || {
        let runnable = all.iter().filter(|one| !one.group);
        let rows: Vec<Vec<String>> = runnable
            .map(|one| vec![format!("s1post {}", one.name), one.about.clone()])
            .collect();
        format!(
            "{}\nMô tả đủ tham số: s1post describe --json. Tả một phần tử: s1post describe <CHỖ>",
            super::out::table(&rows)
        )
    })?;
    Ok(0)
}

fn markdown(files: &Workspace, entry: &Entry, mask: &Redactor) -> String {
    let mut text = String::new();
    let path = find::address(files, &entry.id);
    let kind = entry.kind.title();
    // Ghi vào String thì không bao giờ hỏng.
    let _ = writeln!(text, "# {kind}: {path}\n");
    let _ = writeln!(text, "File: `{}`", find::relative(files, &entry.path));
    match entry.doc.as_ref() {
        Doc::Request(doc) => request(&mut text, files, entry, doc, mask),
        Doc::Collection(doc) => {
            prose(&mut text, &mask.text(&doc.description));
            // Trên collection không còn cấp nào để lấy.
            let kind = doc.auth.as_ref().map_or("noauth", |auth| &auth.kind);
            auth(&mut text, Some(kind));
            variables(&mut text, &doc.variables, mask);
            contents(&mut text, files, entry, mask);
        }
        Doc::Folder(doc) => {
            prose(&mut text, &mask.text(&doc.description));
            auth(&mut text, doc.auth.as_ref().map(|auth| auth.kind.as_str()));
            contents(&mut text, files, entry, mask);
        }
        Doc::Environment(doc) => {
            prose(&mut text, &mask.text(&doc.description));
            variables(&mut text, &doc.variables, mask);
        }
        Doc::WebSocket(doc) => {
            let _ = writeln!(text, "Địa chỉ: `{}`", mask.url(&doc.url));
            prose(&mut text, &mask.text(&doc.description));
            fields(&mut text, "Header", &doc.headers, mask);
            fields(&mut text, "Query param", &doc.params, mask);
        }
        Doc::Grpc(doc) => {
            let _ = writeln!(text, "Địa chỉ: `{}`", mask.url(&doc.url));
            let _ = writeln!(text, "Method: `{}`", doc.method);
            prose(&mut text, &mask.text(&doc.description));
            fields(&mut text, "Metadata", &doc.metadata, mask);
            for message in &doc.messages {
                let _ = writeln!(text, "\n## Tin {}", message.name);
                block(&mut text, "json", &mask.body(&message.text));
            }
        }
        Doc::Dataset(doc) => dataset(&mut text, doc, mask),
        Doc::Mock(doc) => mock(&mut text, files, doc, mask),
    }
    text
}

fn mock(text: &mut String, files: &Workspace, doc: &MockDoc, mask: &Redactor) {
    prose(text, &mask.text(&doc.description));
    let _ = writeln!(text, "\nCổng: {}", doc.port);
    if doc.answers == MockAnswers::Code {
        let _ = writeln!(text, "Trả lời bằng JavaScript");
    }
    for (title, id) in [
        ("Ví dụ lấy từ collection", &doc.collection),
        ("Giá trị biến lấy từ environment", &doc.environment),
    ] {
        if let Some(id) = id {
            let name = match files.get(id) {
                Ok(_) => find::address(files, id),
                Err(_) => "(không còn trong workspace)".to_owned(),
            };
            let _ = writeln!(text, "{title}: {name}");
        }
    }
    if !doc.scenarios.is_empty() {
        let _ = writeln!(text, "\n## Kịch bản\n");
        for scenario in &doc.scenarios {
            let default = if scenario.default {
                " (mặc định)"
            } else {
                ""
            };
            let _ = writeln!(text, "- {}{default}", scenario.name);
        }
    }
    let endpoints = code_endpoints(doc);
    if doc.answers == MockAnswers::Code && !endpoints.is_empty() {
        let _ = writeln!(text, "\n## Địa chỉ\n");
        for one in endpoints {
            let path = mask.text(&one.path);
            let _ = writeln!(text, "- {} `{path}` ({})", one.method, one.file);
        }
    }
}

fn dataset(text: &mut String, doc: &DatasetDoc, mask: &Redactor) {
    prose(text, &mask.text(&doc.description));
    if !doc.sources.is_empty() {
        let _ = writeln!(text, "\n## Nguồn (bảng trong SQL)\n");
        for source in &doc.sources {
            let _ = writeln!(text, "- `{}`: {}", source.name, source.path);
        }
    }
    for view in &doc.views {
        let _ = writeln!(text, "\n## View: {}", view.name);
        prose(text, &mask.text(&view.description));
        block(text, "sql", &mask.text(&view.query));
    }
}

fn prose(text: &mut String, description: &str) {
    if !description.trim().is_empty() {
        let _ = writeln!(text, "\n{}", description.trim());
    }
}

fn auth(text: &mut String, kind: Option<&str>) {
    let kind = match kind {
        Some("noauth") => "không dùng",
        Some(kind) => kind,
        None => "lấy của cấp chứa",
    };
    let _ = writeln!(text, "\nXác thực: {kind}");
}

fn fields(text: &mut String, title: &str, fields: &[Field], mask: &Redactor) {
    if fields.is_empty() {
        return;
    }
    let _ = writeln!(text, "\n## {title}\n");
    for field in fields {
        let value = field.value.as_deref().unwrap_or_default();
        let value = mask.field(&field.name, value);
        let off = if field.enabled { "" } else { " (đang tắt)" };
        let note = match field.description.trim() {
            "" => String::new(),
            note => format!(": {}", note.replace('\n', " ")),
        };
        let _ = writeln!(text, "- `{}` = `{value}`{off}{note}", field.name);
    }
}

/// Giá trị của biến bí mật không nằm trong file nên chỉ nói tên.
fn variables(text: &mut String, variables: &[VariableDoc], mask: &Redactor) {
    if variables.is_empty() {
        return;
    }
    let _ = writeln!(text, "\n## Biến\n");
    for variable in variables {
        let value = match &variable.value {
            _ if variable.secret => "(bí mật)".to_owned(),
            Some(value) => {
                let value = s1post_core::value_to_text(value);
                format!("`{}`", mask.field(&variable.name, &value))
            }
            None => "(chưa đặt)".to_owned(),
        };
        let _ = writeln!(text, "- `{}`: {value}", variable.name);
    }
}

fn contents(text: &mut String, files: &Workspace, entry: &Entry, mask: &Redactor) {
    let _ = writeln!(text, "\n## Bên trong\n");
    let mut waiting: Vec<(&str, usize)> = entry
        .children
        .iter()
        .rev()
        .map(|id| (id.as_str(), 0))
        .collect();
    while let Some((id, depth)) = waiting.pop() {
        let Ok(child) = files.get(id) else {
            continue;
        };
        let pad = "  ".repeat(depth);
        let name = child.doc.name();
        let _ = match child.doc.as_ref() {
            Doc::Request(doc) => {
                writeln!(
                    text,
                    "{pad}- {} {name}: `{}`",
                    doc.method,
                    mask.url(&doc.url)
                )
            }
            Doc::WebSocket(doc) => writeln!(text, "{pad}- WS {name}: `{}`", mask.url(&doc.url)),
            Doc::Grpc(doc) => writeln!(text, "{pad}- gRPC {name}: `{}`", mask.url(&doc.url)),
            _ => writeln!(text, "{pad}- {name}/"),
        };
        waiting.extend(
            child
                .children
                .iter()
                .rev()
                .map(|id| (id.as_str(), depth + 1)),
        );
    }
}

fn block(text: &mut String, language: &str, content: &str) {
    // Nội dung có ``` thì hàng rào phải dài hơn.
    let mut fence = "```".to_owned();
    while content.contains(&fence) {
        fence.push('`');
    }
    let cut: String = content.chars().take(BODY).collect();
    let more = if cut.len() < content.len() {
        "\n… (đã cắt bớt)"
    } else {
        ""
    };
    let _ = writeln!(text, "\n{fence}{language}\n{cut}{more}\n{fence}");
}

fn request(text: &mut String, files: &Workspace, entry: &Entry, doc: &RequestDoc, mask: &Redactor) {
    let _ = writeln!(text, "\n`{} {}`", doc.method, mask.url(&doc.url));
    prose(text, &mask.text(&doc.description));
    fields(text, "Path param", &doc.path_params, mask);
    fields(text, "Query param", &doc.params, mask);
    fields(text, "Header", &doc.headers, mask);
    auth(text, doc.auth.as_ref().map(|auth| auth.kind.as_str()));
    let body = view::body(mask, &doc.body);
    if body["type"] != "none" {
        let _ = writeln!(text, "\n## Body");
        match body["text"].as_str() {
            Some(content) => block(text, body["type"].as_str().unwrap_or_default(), content),
            None => block(text, "json", &format!("{body:#}")),
        }
    }
    for (title, script) in [
        ("Script trước khi gửi", &doc.scripts.before_request),
        ("Script sau khi nhận", &doc.scripts.after_response),
    ] {
        if !script.trim().is_empty() {
            let _ = writeln!(text, "\n## {title}");
            block(text, "js", &mask.text(script));
        }
    }
    for example in &doc.examples {
        let _ = writeln!(
            text,
            "\n## Ví dụ: {} ({})",
            example.name, example.response.status
        );
        if !example.response.base64 && !example.response.body.is_empty() {
            block(text, "", &mask.body(&example.response.body));
        }
    }
    used(text, files, entry, doc);
}

/// Các biến request dùng và nơi khai báo chúng.
fn used(text: &mut String, files: &Workspace, entry: &Entry, doc: &RequestDoc) {
    let written = serde_json::to_value(doc).unwrap_or_default();
    let mut names = BTreeSet::new();
    template_names(&written, &mut names);
    if names.is_empty() {
        return;
    }
    let declares = |id: &str, name: &str| {
        files.get(id).is_ok_and(|entry| match entry.doc.as_ref() {
            Doc::Environment(doc) => doc.variables.iter().any(|one| one.name == name),
            Doc::Collection(doc) => doc.variables.iter().any(|one| one.name == name),
            _ => false,
        })
    };
    let top = files.lineage(&entry.id).last().map(|top| top.id.clone());
    let _ = writeln!(text, "\n## Biến được dùng\n");
    for name in names {
        let mut places = vec![];
        if top.as_deref().is_some_and(|top| declares(top, &name)) {
            places.push("collection".to_owned());
        }
        if declares(GLOBALS, &name) {
            places.push("biến toàn cục".to_owned());
        }
        for id in files.environments() {
            if declares(id, &name)
                && let Ok(environment) = files.get(id)
            {
                places.push(format!("environment {}", environment.doc.name()));
            }
        }
        let places = match places.is_empty() {
            true => "chưa khai báo ở đâu".to_owned(),
            false => places.join(", "),
        };
        let _ = writeln!(text, "- `{{{{{name}}}}}`: {places}");
    }
}

/// Tên trong `{{…}}`, trừ biến có sẵn, câu hỏi và chỗ trỏ tới két hay biến môi trường của máy.
fn template_names(value: &Value, names: &mut BTreeSet<String>) {
    match value {
        Value::String(text) => {
            for part in text.split("{{").skip(1) {
                let Some((name, _)) = part.split_once("}}") else {
                    continue;
                };
                let special = name.starts_with(['$', '?']) || name.contains(':');
                if !name.is_empty() && !special && !name.contains(['{', '\n']) {
                    names.insert(name.to_owned());
                }
            }
        }
        Value::Array(all) => all.iter().for_each(|one| template_names(one, names)),
        Value::Object(all) => all.values().for_each(|one| template_names(one, names)),
        _ => {}
    }
}
