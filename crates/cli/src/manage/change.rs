//! Đặt những thay đổi gõ trên dòng lệnh vào một phần tử.

mod address;
mod body;

use anyhow::Result;
use s1post_shared::search::auth;
use s1post_store::{AuthDoc, Field, RequestDoc, Scripts};
use serde_json::{Map, Value};

use super::{input::Input, safe};
use crate::{
    args::{RequestChange, SharedChange},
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
    set_auth(doc.auth, change)?;
    if let Some(text) = &change.script_before {
        doc.scripts.before_request = input.read(text)?;
    }
    if let Some(text) = &change.script_after {
        doc.scripts.after_response = input.read(text)?;
    }
    Ok(())
}

fn set_auth(own: &mut Option<AuthDoc>, change: &SharedChange) -> Result<()> {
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
    if kind.as_deref() == Some("noauth") {
        kind = Some("none".to_owned());
    }
    match kind.as_deref() {
        Some("inherit") => *own = None,
        Some(kind) if kind != "none" && !auth::kinds().any(|known| known == kind) => {
            let known: Vec<_> = auth::kinds().collect();
            return Err(Fail::usage(format!(
                "không có kiểu xác thực \"{kind}\", chọn một trong: none, inherit, {}",
                known.join(", ")
            ))
            .into());
        }
        Some(kind) => {
            // Đổi kiểu thì tham số của kiểu trước không còn nghĩa.
            let same = own.as_ref().is_some_and(|own| own.kind == kind);
            if !same {
                *own = Some(AuthDoc {
                    kind: kind.to_owned(),
                    params: Map::new(),
                });
            }
        }
        None if given.is_empty() => {}
        None if own.is_none() => {
            return Err(Fail::usage("chưa có kiểu xác thực, thêm --auth <KIỂU>").into());
        }
        None => {}
    }
    if let Some(own) = own {
        for (name, value) in given {
            own.params.insert(name, Value::from(value));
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

/// Các cặp `tên=giá trị` của một cờ dùng được nhiều lần, đã chặn thứ trông như bí mật.
fn pairs(typed: &[String], flag: &str) -> Result<Vec<(String, String)>> {
    typed
        .iter()
        .map(|text| {
            let (name, value) = pair(text, flag)?;
            safe::field(&name, &value)?;
            Ok((name, value))
        })
        .collect()
}

pub fn set_headers(headers: &mut Vec<Field>, typed: &[String]) -> Result<()> {
    let mut given = vec![];
    for text in typed {
        let (name, value) = header(text)?;
        safe::field(&name, &value)?;
        given.push((name, value));
    }
    set_fields(headers, &given, true);
    Ok(())
}

/// Đặt các dòng: thay mọi dòng cùng tên đang có và giữ chỗ của dòng đầu. Một tên gõ nhiều lần trong
/// một lệnh là nhiều dòng, như `?id=1&id=2`.
fn set_fields(fields: &mut Vec<Field>, typed: &[(String, String)], any_case: bool) {
    let same = |one: &str, other: &str| match any_case {
        true => one.eq_ignore_ascii_case(other),
        false => one == other,
    };
    for (nth, (name, value)) in typed.iter().enumerate() {
        let mut field = Field::new(name, value);
        let again = typed[..nth].iter().any(|(before, _)| same(before, name));
        let at = if again {
            let last = fields.iter().rposition(|one| same(&one.name, name));
            last.map(|at| at + 1)
        } else {
            let first = fields.iter().position(|one| same(&one.name, name));
            if let Some(at) = first {
                field.description.clone_from(&fields[at].description);
            }
            fields.retain(|one| !same(&one.name, name));
            first
        };
        fields.insert(at.unwrap_or(fields.len()), field);
    }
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

pub fn request(doc: &mut RequestDoc, change: &RequestChange, input: &mut Input) -> Result<()> {
    if let Some(url) = &change.url {
        safe::url(url)?;
        address::set(doc, url);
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
    set_headers(&mut doc.headers, &change.header)?;
    for name in &change.remove_param {
        remove_field(&mut doc.params, name, false, "param")?;
    }
    set_fields(&mut doc.params, &pairs(&change.param, "--param")?, false);
    let path_params = pairs(&change.path_param, "--path-param")?;
    set_fields(&mut doc.path_params, &path_params, false);
    body::set(&mut doc.body, change, input)?;
    body::graphql(&mut doc.body, change, input)?;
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
