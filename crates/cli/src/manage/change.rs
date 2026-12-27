//! Đặt những thay đổi gõ trên dòng lệnh vào một phần tử.

use anyhow::Result;
use s1post_store::{AuthDoc, BodyDoc, BodyKind, Field, PartDoc, PartKind, RequestDoc, Scripts};
use serde_json::{Map, Value};

use super::{input::Input, safe};
use crate::{
    args::{BodyType, RequestChange, SharedChange},
    fail::Fail,
};

/// Phần chung của collection, folder và request.
pub struct Shared<'a> {
    pub description: &'a mut String,
    pub tags: &'a mut Vec<String>,
    pub auth: &'a mut Option<AuthDoc>,
    pub scripts: &'a mut Scripts,
}

pub fn shared(doc: Shared<'_>, change: &SharedChange, input: &mut Input) -> Result<()> {
    if let Some(text) = &change.description {
        *doc.description = input.read(text)?;
    }
    if !change.tag.is_empty() {
        let tags = change.tag.iter().map(|tag| tag.trim().to_owned());
        *doc.tags = tags.filter(|tag| !tag.is_empty()).collect();
    }
    auth(doc.auth, change)?;
    if let Some(text) = &change.script_before {
        doc.scripts.before_request = input.read(text)?;
    }
    if let Some(text) = &change.script_after {
        doc.scripts.after_response = input.read(text)?;
    }
    Ok(())
}

fn auth(auth: &mut Option<AuthDoc>, change: &SharedChange) -> Result<()> {
    let mut given: Vec<(String, String)> = vec![];
    for text in &change.auth_param {
        given.push(pair(text, "--auth-param")?);
    }
    let mut kind = change.auth.clone();
    if let Some(user) = &change.user {
        let (name, password) = user.split_once(':').unwrap_or((user, ""));
        given.push(("username".to_owned(), name.to_owned()));
        given.push(("password".to_owned(), password.to_owned()));
        kind.get_or_insert_with(|| "basic".to_owned());
    }
    if let Some(token) = &change.bearer {
        given.push(("token".to_owned(), token.clone()));
        kind.get_or_insert_with(|| "bearer".to_owned());
    }
    for (name, value) in &given {
        safe::auth_param(name, value)?;
    }
    match kind.as_deref() {
        Some("inherit") => *auth = None,
        Some(kind) => {
            // Đổi kiểu thì tham số của kiểu trước không còn nghĩa.
            let same = auth.as_ref().is_some_and(|auth| auth.kind == kind);
            if !same {
                *auth = Some(AuthDoc {
                    kind: kind.to_owned(),
                    params: Map::new(),
                });
            }
        }
        None if given.is_empty() => {}
        None if auth.is_none() => {
            return Err(Fail::usage("chưa có kiểu xác thực, thêm --auth <KIỂU>").into());
        }
        None => {}
    }
    if let Some(auth) = auth {
        for (name, value) in given {
            auth.params.insert(name, Value::from(value));
        }
    }
    Ok(())
}

fn pair(text: &str, flag: &str) -> Result<(String, String)> {
    match text.split_once('=') {
        Some((name, value)) if !name.trim().is_empty() => {
            Ok((name.trim().to_owned(), value.to_owned()))
        }
        _ => Err(Fail::usage(format!("{flag} cần dạng TÊN=GIÁ TRỊ")).into()),
    }
}

pub fn header(text: &str) -> Result<(String, String)> {
    match text.split_once(':') {
        Some((name, value)) if !name.trim().is_empty() => {
            Ok((name.trim().to_owned(), value.trim().to_owned()))
        }
        _ => Err(Fail::usage("header cần dạng \"Tên: giá trị\"").into()),
    }
}

/// Đặt một dòng, thay mọi dòng cùng tên và giữ chỗ của dòng đầu.
pub fn set_field(fields: &mut Vec<Field>, name: &str, value: String, any_case: bool) {
    let same = |one: &Field| match any_case {
        true => one.name.eq_ignore_ascii_case(name),
        false => one.name == name,
    };
    let at = fields.iter().position(&same);
    let description = at.map(|at| fields[at].description.clone());
    fields.retain(|one| !same(one));
    let field = Field {
        name: name.to_owned(),
        value: Some(value),
        description: description.unwrap_or_default(),
        enabled: true,
    };
    fields.insert(at.unwrap_or(fields.len()), field);
}

fn remove_field(fields: &mut Vec<Field>, name: &str, any_case: bool, what: &str) -> Result<()> {
    let before = fields.len();
    fields.retain(|one| match any_case {
        true => !one.name.eq_ignore_ascii_case(name),
        false => one.name != name,
    });
    if fields.len() == before {
        return Err(Fail::not_found(format!("request không có {what} \"{name}\"")).into());
    }
    Ok(())
}

/// Phần sau dấu `?` nằm ở bảng param, giữ nguyên chữ như người dùng gõ.
fn split_url(url: &str) -> (&str, Option<Vec<Field>>) {
    let Some((address, query)) = url.split_once('?') else {
        return (url, None);
    };
    let fields = query
        .split('&')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let (name, value) = match part.split_once('=') {
                Some((name, value)) => (name, Some(value.to_owned())),
                None => (part, None),
            };
            Field {
                name: name.to_owned(),
                value,
                ..Field::default()
            }
        });
    (address, Some(fields.collect()))
}

pub fn request(doc: &mut RequestDoc, change: &RequestChange, input: &mut Input) -> Result<()> {
    if let Some(url) = &change.url {
        safe::url(url)?;
        let (address, params) = split_url(url.trim());
        doc.url = address.to_owned();
        if let Some(params) = params {
            doc.params = params;
        }
    }
    if let Some(method) = &change.method {
        doc.method = method_of(method)?;
    }
    if change.clear_params {
        doc.params.clear();
    }
    for name in &change.remove_header {
        remove_field(&mut doc.headers, name, true, "header")?;
    }
    for text in &change.header {
        let (name, value) = header(text)?;
        safe::field(&name, &value)?;
        set_field(&mut doc.headers, &name, value, true);
    }
    for name in &change.remove_param {
        remove_field(&mut doc.params, name, false, "param")?;
    }
    for text in &change.param {
        let (name, value) = pair(text, "--param")?;
        safe::field(&name, &value)?;
        set_field(&mut doc.params, &name, value, false);
    }
    for text in &change.path_param {
        let (name, value) = pair(text, "--path-param")?;
        safe::field(&name, &value)?;
        set_field(&mut doc.path_params, &name, value, false);
    }
    body(&mut doc.body, change, input)?;
    graphql(&mut doc.body, change, input)?;
    let shared_doc = Shared {
        description: &mut doc.description,
        tags: &mut doc.tags,
        auth: &mut doc.auth,
        scripts: &mut doc.scripts,
    };
    shared(shared_doc, &change.shared, input)
}

/// Method là một từ theo HTTP, hoặc `{{biến}}` sẽ thành một từ như thế lúc gửi.
fn method_of(typed: &str) -> Result<String> {
    let typed = typed.trim();
    if typed.contains("{{") {
        return Ok(typed.to_owned());
    }
    let token = |c: char| c.is_ascii_alphanumeric() || "!#$%&'*+-.^_`|~".contains(c);
    if typed.is_empty() || !typed.chars().all(token) {
        return Err(Fail::usage(format!(
            "method \"{typed}\" không gửi được: chỉ gồm chữ, số và không có khoảng trắng"
        ))
        .into());
    }
    Ok(typed.to_ascii_uppercase())
}

fn kind_of(typed: BodyType) -> BodyKind {
    match typed {
        BodyType::None => BodyKind::None,
        BodyType::Json => BodyKind::Json,
        BodyType::Xml => BodyKind::Xml,
        BodyType::Html => BodyKind::Html,
        BodyType::Javascript => BodyKind::JavaScript,
        BodyType::Text => BodyKind::Text,
        BodyType::Form => BodyKind::Form,
        BodyType::Multipart => BodyKind::Multipart,
        BodyType::File => BodyKind::File,
        BodyType::Graphql => BodyKind::GraphQl,
    }
}

/// Loại đoán theo chữ khi request chưa có body chữ.
fn guess(text: &str) -> BodyKind {
    let text = text.trim_start();
    if text.starts_with(['{', '[']) && !text.starts_with("{{") {
        BodyKind::Json
    } else if text.starts_with('<') {
        BodyKind::Xml
    } else {
        BodyKind::Text
    }
}

fn body(body: &mut BodyDoc, change: &RequestChange, input: &mut Input) -> Result<()> {
    if let Some(typed) = change.body_type {
        body.kind = kind_of(typed);
    }
    if !change.form.is_empty() {
        return form(body, &change.form);
    }
    let Some(typed) = &change.body else {
        return Ok(());
    };
    if body.kind == BodyKind::File {
        body.file = typed.clone();
        return Ok(());
    }
    let text = input.read(typed)?;
    match body.kind {
        BodyKind::GraphQl => body.query = text,
        BodyKind::Json | BodyKind::Xml | BodyKind::Html | BodyKind::JavaScript | BodyKind::Text => {
            body.text = text
        }
        BodyKind::None | BodyKind::Form | BodyKind::Multipart | BodyKind::File => {
            if matches!(change.body_type, Some(BodyType::Form | BodyType::Multipart)) {
                return Err(Fail::usage("body dạng form đặt bằng --form tên=giá trị").into());
            }
            body.kind = guess(&text);
            body.text = text;
        }
    }
    Ok(())
}

fn graphql(body: &mut BodyDoc, change: &RequestChange, input: &mut Input) -> Result<()> {
    if change.variables.is_none() && change.operation_name.is_none() {
        return Ok(());
    }
    if body.kind == BodyKind::None {
        body.kind = BodyKind::GraphQl;
    }
    if body.kind != BodyKind::GraphQl {
        return Err(Fail::usage(
            "--variables và --operation-name chỉ dùng với body GraphQL, thêm --body-type graphql",
        )
        .into());
    }
    if let Some(typed) = &change.variables {
        body.variables = input.read(typed)?;
    }
    if let Some(name) = &change.operation_name {
        body.operation_name = name.trim().to_owned();
    }
    Ok(())
}

fn form(body: &mut BodyDoc, cells: &[String]) -> Result<()> {
    let cells = cells
        .iter()
        .map(|cell| pair(cell, "--form"))
        .collect::<Result<Vec<_>>>()?;
    let has_file = cells.iter().any(|(_, value)| value.starts_with('@'));
    if body.kind != BodyKind::Multipart {
        if has_file && body.kind == BodyKind::Form && !body.form.is_empty() {
            return Err(
                Fail::usage("form này không gửi được file, thêm --body-type multipart").into(),
            );
        }
        body.kind = if has_file {
            BodyKind::Multipart
        } else {
            BodyKind::Form
        };
    }
    for (name, value) in cells {
        if body.kind == BodyKind::Form {
            safe::field(&name, &value)?;
            set_field(&mut body.form, &name, value, false);
            continue;
        }
        let mut part = PartDoc {
            name: name.clone(),
            ..PartDoc::default()
        };
        match value.strip_prefix('@') {
            Some(path) if !path.starts_with('@') => {
                part.kind = PartKind::File;
                part.files = vec![path.to_owned()];
            }
            other => {
                part.value = other.map_or_else(|| value.clone(), str::to_owned);
                safe::field(&name, &part.value)?;
            }
        }
        match body.parts.iter_mut().find(|one| one.name == name) {
            Some(old) => *old = part,
            None => body.parts.push(part),
        }
    }
    Ok(())
}
