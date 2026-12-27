//! `s1post collection`, `folder` và `request`.

use std::fmt::Write;

use anyhow::{Result, anyhow, bail};
use s1post_store::{CollectionDoc, Doc, Entry, FolderDoc, Kind, Place, RequestDoc, Workspace};
use serde_json::{Value, json};

use super::{
    change::{self, Shared},
    find,
    input::Input,
    out::{Out, table},
    score,
    space::Space,
    trash, view,
};
use crate::{
    args::{CollectionCommand, FolderCommand, RequestChange, RequestCommand, SharedChange},
    fail::{Code, Fail},
    text::clean,
};

mod socket;

const GROUPS: [Kind; 2] = [Kind::Collection, Kind::Folder];
/// Những gì gửi được: request HTTP và mục WebSocket.
const SENDABLE: [Kind; 2] = [Kind::Request, Kind::WebSocket];

pub async fn collection(command: CollectionCommand, space: &mut Space, out: &Out) -> Result<u8> {
    let find = |space: &Space, key: &str| id(space, key, &[Kind::Collection], "collection");
    match command {
        CollectionCommand::Migrate { .. } => unreachable!("migrate chạy trước khi mở workspace"),
        CollectionCommand::List { filter } => collections(space, out, filter.as_deref())?,
        CollectionCommand::Get { item } => group(space, out, &find(space, &item)?)?,
        CollectionCommand::Score {
            item,
            min_score,
            export,
        } => {
            let id = find(space, &item)?;
            return score::run(space, out, &id, min_score, export.as_deref());
        }
        CollectionCommand::Create {
            name,
            force,
            change,
        } => {
            let mut doc = Doc::Collection(CollectionDoc {
                name: find::normal(&name),
                ..CollectionDoc::default()
            });
            apply_group(space, &mut doc, &change)?;
            if force {
                throw_twin(space, out, &doc)?;
            }
            create(space, out, doc, None)?;
        }
        CollectionCommand::Update { item, name, change } => {
            let id = find(space, &item)?;
            update_group(space, out, &id, name, &change)?;
        }
        CollectionCommand::Delete { item } => {
            let id = find(space, &item)?;
            delete(space, out, &id).await?;
        }
    }
    Ok(0)
}

pub async fn folder(command: FolderCommand, space: &mut Space, out: &Out) -> Result<u8> {
    let find = |space: &Space, key: &str| id(space, key, &[Kind::Folder], "folder");
    match command {
        FolderCommand::List { place } => {
            let within = within(space, place.as_deref())?;
            list(space, out, &within, &[Kind::Folder], None)?;
        }
        FolderCommand::Get { item } => group(space, out, &find(space, &item)?)?,
        FolderCommand::Create {
            place,
            name,
            change,
        } => {
            let parent = id(space, &place, &GROUPS, "collection hay folder")?;
            let mut doc = Doc::Folder(FolderDoc {
                name: find::normal(&name),
                ..FolderDoc::default()
            });
            apply_group(space, &mut doc, &change)?;
            create(space, out, doc, Some(parent))?;
        }
        FolderCommand::Update { item, name, change } => {
            let id = find(space, &item)?;
            update_group(space, out, &id, name, &change)?;
        }
        FolderCommand::Delete { item } => {
            let id = find(space, &item)?;
            delete(space, out, &id).await?;
        }
    }
    Ok(0)
}

pub async fn request(command: RequestCommand, space: &mut Space, out: &Out) -> Result<u8> {
    let find = |space: &Space, key: &str| id(space, key, &SENDABLE, "request");
    match command {
        RequestCommand::List { place, method } => {
            let within = within(space, place.as_deref())?;
            list(space, out, &within, &SENDABLE, method.as_deref())?;
        }
        RequestCommand::Get { item, show_secrets } => {
            get_request(space, out, &find(space, &item)?, show_secrets)?;
        }
        RequestCommand::Create {
            place,
            name,
            kind,
            change,
        } => {
            let parent = id(space, &place, &GROUPS, "collection hay folder")?;
            let doc = socket::new_item(&name, kind, &change, &mut Input::new(space.files.root()))?;
            create(space, out, doc, Some(parent))?;
        }
        RequestCommand::Update { item, name, change } => {
            let id = find(space, &item)?;
            edit_request(space, out, &id, name, &change)?;
        }
        RequestCommand::Delete { item } => {
            let id = find(space, &item)?;
            delete(space, out, &id).await?;
        }
    }
    Ok(0)
}

pub fn id(space: &Space, key: &str, kinds: &[Kind], what: &str) -> Result<String> {
    Ok(find::item(&space.files, key, kinds, what)?.id.clone())
}

/// Phần tử còn đọc được, cùng bản đang có trên đĩa.
pub fn open(space: &Space, id: &str) -> Result<(Doc, String)> {
    let entry = space.files.get(id)?;
    if let Some(problem) = &entry.problem {
        let file = find::relative(&space.files, &entry.path);
        bail!("{file} đang hỏng, sửa file trước: {}", problem.message);
    }
    Ok((entry.doc.as_ref().clone(), entry.revision.clone()))
}

fn apply_group(space: &Space, doc: &mut Doc, change: &SharedChange) -> Result<()> {
    let shared = match doc {
        Doc::Collection(doc) => Shared {
            description: &mut doc.description,
            tags: &mut doc.tags,
            auth: &mut doc.auth,
            scripts: &mut doc.scripts,
        },
        Doc::Folder(doc) => Shared {
            description: &mut doc.description,
            tags: &mut doc.tags,
            auth: &mut doc.auth,
            scripts: &mut doc.scripts,
        },
        _ => return Err(anyhow!("đây không phải collection hay folder")),
    };
    change::shared(shared, change, &mut Input::new(space.files.root()))
}

fn rename(doc: &mut Doc, name: Option<String>) {
    let Some(name) = name.map(|name| find::normal(&name)) else {
        return;
    };
    match doc {
        Doc::Collection(doc) => doc.name = name,
        Doc::Folder(doc) => doc.name = name,
        Doc::Request(doc) => doc.name = name,
        Doc::Environment(doc) => doc.name = name,
        Doc::Dataset(doc) => doc.name = name,
        Doc::WebSocket(doc) => doc.name = name,
        Doc::Mock(doc) => doc.name = name,
    }
}

fn update_group(
    space: &mut Space,
    out: &Out,
    id: &str,
    name: Option<String>,
    change: &SharedChange,
) -> Result<()> {
    let (mut doc, revision) = open(space, id)?;
    let before = doc.clone();
    rename(&mut doc, name);
    apply_group(space, &mut doc, change)?;
    save(space, out, id, &before, doc, &revision)
}

fn edit_request(
    space: &mut Space,
    out: &Out,
    id: &str,
    name: Option<String>,
    change: &RequestChange,
) -> Result<()> {
    let (mut doc, revision) = open(space, id)?;
    let before = doc.clone();
    rename(&mut doc, name);
    let mut input = Input::new(space.files.root());
    match &mut doc {
        Doc::Request(request) => change::request(request, change, &mut input)?,
        Doc::WebSocket(socket) => socket::change(socket, change, &mut input)?,
        _ => bail!("đây không phải request"),
    }
    save(space, out, id, &before, doc, &revision)
}

/// Không đổi gì thì không đụng file, để Git không thấy thay đổi thừa.
pub fn save(
    space: &mut Space,
    out: &Out,
    id: &str,
    before: &Doc,
    after: Doc,
    revision: &str,
) -> Result<()> {
    if after.name().is_empty() {
        return Err(Fail::usage("tên không được để trống").into());
    }
    let changed = *before != after;
    if changed {
        space.files.save(id, after, Some(revision))?;
    }
    let entry = space.files.get(id)?;
    let mut all = find::view(&space.files, entry);
    all["changed"] = json!(changed);
    out.emit(&all, || {
        let address = find::address(&space.files, id);
        match changed {
            true => format!("Đã sửa {address}"),
            false => format!("{address} đã đúng như vậy, không có gì để ghi"),
        }
    })
}

/// `--force`: bản cũ cùng tên vào thùng rác. Có vài bản thì không biết người dùng muốn thay bản nào.
fn throw_twin(space: &mut Space, out: &Out, doc: &Doc) -> Result<()> {
    let name = find::folded(doc.name());
    let twins: Vec<String> = space
        .files
        .collections()
        .iter()
        .filter(|id| {
            let entry = space.files.get(id);
            entry.is_ok_and(|one| find::folded(one.doc.name()) == name)
        })
        .cloned()
        .collect();
    match twins.len() {
        0 => Ok(()),
        1 => {
            let place = trash::throw(space, &twins)?;
            out.note(&format!("Đã bỏ bản cũ. {place}"));
            Ok(())
        }
        count => Err(Fail::new(
            Code::Ambiguous,
            format!(
                "có {count} collection tên \"{}\", hãy xóa bản muốn thay bằng ID rồi tạo lại",
                doc.name()
            ),
        )
        .into()),
    }
}

pub fn create(space: &mut Space, out: &Out, doc: Doc, parent: Option<String>) -> Result<()> {
    if doc.name().is_empty() {
        return Err(Fail::usage("tên không được để trống").into());
    }
    let kind = doc.kind();
    let name = find::folded(doc.name());
    let beside: Vec<String> = match &parent {
        Some(parent) => space.files.get(parent)?.children.clone(),
        None => space.files.collections().to_vec(),
    };
    let twin = beside.iter().any(|id| {
        let entry = space.files.get(id);
        entry.is_ok_and(|one| one.kind == kind && find::folded(one.doc.name()) == name)
    });
    let place = Place {
        parent,
        index: None,
    };
    let id = space.files.add(doc, &place)?;
    let entry = space.files.get(&id)?;
    let address = find::address(&space.files, &id);
    if twin {
        out.note(&format!(
            "Lưu ý: chỗ này đã có mục tên như vậy. Chỉ riêng mục vừa tạo bằng ID {id}"
        ));
    }
    let file = find::relative(&space.files, &entry.path);
    out.emit(&find::view(&space.files, entry), || {
        format!("Đã tạo {address} ({file})")
    })
}

async fn delete(space: &mut Space, out: &Out, id: &str) -> Result<()> {
    let entry = space.files.get(id)?;
    let gone = find::view(&space.files, entry);
    let address = find::address(&space.files, id);
    let title = entry.kind.title();
    let inside = below(&space.files, entry).len();
    let extra = match inside {
        0 => String::new(),
        inside => format!(" cùng {inside} mục bên trong"),
    };
    out.confirm(&format!("Xóa {title} \"{address}\"{extra}?"))
        .await?;
    let place = trash::throw(space, &[id.to_owned()])?;
    out.emit(&json!({"deleted": gone, "inside": inside}), || {
        format!("Đã xóa {title} \"{address}\"{extra}. {place}")
    })
}

/// Mọi phần tử nằm trong, theo đúng thứ tự trong cây.
pub fn below<'a>(files: &'a Workspace, entry: &'a Entry) -> Vec<&'a Entry> {
    let mut all = vec![];
    for id in &entry.children {
        if let Ok(child) = files.get(id) {
            all.push(child);
            all.extend(below(files, child));
        }
    }
    all
}

fn within(space: &Space, place: Option<&str>) -> Result<Vec<String>> {
    Ok(match place {
        Some(key) => vec![id(space, key, &GROUPS, "collection hay folder")?],
        None => space.files.collections().to_vec(),
    })
}

/// Mục WebSocket không có method, chữ `WS` đứng vào chỗ đó.
fn method(doc: &Doc) -> Option<&str> {
    match doc {
        Doc::Request(doc) => Some(&doc.method),
        Doc::WebSocket(_) => Some("WS"),
        _ => None,
    }
}

fn list(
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

fn collections(space: &Space, out: &Out, filter: Option<&str>) -> Result<()> {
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

fn group(space: &Space, out: &Out, id: &str) -> Result<()> {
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

fn get_request(space: &Space, out: &Out, id: &str, show: bool) -> Result<()> {
    let entry = space.files.get(id)?;
    let mask = view::mask(show);
    let doc = match open(space, id)?.0 {
        Doc::Request(doc) => doc,
        Doc::WebSocket(doc) => return socket::get(space, out, entry, &doc, &mask),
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
