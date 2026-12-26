//! Request nào bị gửi kèm: đích của `{{$response(...)}}` và request đăng nhập của phần xác thực.

use std::collections::{HashSet, VecDeque};

use s1post_dynamic::expression::{Expression, Resend, Source};
use serde_json::Value;

use crate::{AuthDoc, Doc, Entry, RequestDoc, StoreError, VariableDoc, Workspace};

/// Kiểu xác thực lấy token từ response của một request khác.
const LOGIN_REQUEST: &str = "loginRequest";

/// Tách `Tên #đầu-của-ID` thành tên và phần đầu của ID. Cách ghi này là việc của engine.
pub type SplitKey = fn(&str) -> Option<(&str, &str)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Response,
    Login,
}

/// Một request sẽ bị gửi kèm, và vì sao.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Along {
    pub id: String,
    pub why: Why,
}

impl Workspace {
    /// ID thắng, rồi tới phần đầu của ID mà bộ chọn ghi sau tên, rồi mới tới tên.
    pub fn find_request(&self, key: &str, split: SplitKey) -> Result<Option<String>, StoreError> {
        if self.get(key).is_ok() {
            return Ok(Some(key.to_owned()));
        }
        let (name, prefix) = split(key).map_or((key, None), |(name, id)| (name, Some(id)));
        let mut by_id = vec![];
        let mut by_name = vec![];
        let mut waiting = self.collections().to_vec();
        while let Some(id) = waiting.pop() {
            let entry = self.get(&id)?;
            waiting.extend(entry.children.iter().cloned());
            let Doc::Request(doc) = entry.doc.as_ref() else {
                continue;
            };
            if prefix.is_some_and(|prefix| id.starts_with(prefix)) {
                by_id.push(id.clone());
            }
            if doc.name == name {
                by_name.push(id);
            }
        }
        for found in [by_id, by_name] {
            match found.as_slice() {
                [] => {}
                [only] => return Ok(Some(only.clone())),
                _ => {
                    return Err(StoreError::Refused(format!(
                        "có nhiều request tên \"{name}\". Chọn lại bằng bộ chọn response để chỉ đúng một request"
                    )));
                }
            }
        }
        Ok(None)
    }

    /// Mọi request mà việc gửi những request `from` sẽ kéo theo, qua mọi tầng, kể cả ở collection
    /// khác. `variable` cho giá trị của biến đặt ngoài collection, vì biến cũng chứa được `$response`.
    ///
    /// Tên không tìm ra hay trùng thì bỏ qua: lúc gửi sẽ báo lỗi đúng chỗ.
    pub fn sent_along(
        &self,
        from: &[String],
        split: SplitKey,
        variable: &dyn Fn(&str) -> Option<String>,
    ) -> Vec<Along> {
        let mut found: Vec<Along> = vec![];
        let mut seen: HashSet<String> = from.iter().cloned().collect();
        let mut waiting: VecDeque<String> = from.iter().cloned().collect();
        while let Some(id) = waiting.pop_front() {
            for (key, why) in self.references(&id, variable) {
                let Ok(Some(id)) = self.find_request(&key, split) else {
                    continue;
                };
                let along = Along { id, why };
                if seen.insert(along.id.clone()) {
                    waiting.push_back(along.id.clone());
                }
                if !found.contains(&along) {
                    found.push(along);
                }
            }
        }
        found
    }

    fn references(
        &self,
        id: &str,
        variable: &dyn Fn(&str) -> Option<String>,
    ) -> Vec<(String, Why)> {
        let lineage = self.lineage(id);
        let Some(Doc::Request(request)) = lineage.first().map(|entry| entry.doc.as_ref()) else {
            return vec![];
        };
        let auth = lineage.iter().find_map(|entry| auth_of(&entry.doc));
        let mut texts = vec![];
        strings(&sent_part(request, auth), &mut texts);

        let mut found = vec![];
        let login = auth.filter(|auth| auth.kind == LOGIN_REQUEST);
        if let Some(key) = login.and_then(|auth| auth.params.get("request")?.as_str()) {
            found.push((key.to_owned(), Why::Login));
        }
        let mut used = HashSet::new();
        let mut at = 0;
        while at < texts.len() {
            let text = texts[at].clone();
            at += 1;
            for inner in braces(&text) {
                let Some(Ok(expression)) = Expression::parse(inner) else {
                    push_value(inner, &lineage, variable, &mut used, &mut texts);
                    continue;
                };
                for name in expression.variables() {
                    push_value(name, &lineage, variable, &mut used, &mut texts);
                }
                if let Source::Response(wanted) = expression.source
                    && wanted.resend != Resend::Never
                {
                    found.push((wanted.request, Why::Response));
                }
            }
        }
        found
    }
}

/// Giá trị của biến được gọi cũng phải đọc, mỗi biến một lần.
fn push_value(
    name: &str,
    lineage: &[&Entry],
    variable: &dyn Fn(&str) -> Option<String>,
    used: &mut HashSet<String>,
    texts: &mut Vec<String>,
) {
    if !used.insert(name.to_owned()) {
        return;
    }
    let own = lineage.iter().find_map(|entry| {
        let all = variables_of(&entry.doc);
        let found = all.iter().find(|one| one.enabled && one.name == name)?;
        found.value.clone()
    });
    let value = match own {
        Some(Value::String(value)) => Some(value),
        Some(value) => Some(value.to_string()),
        None => variable(name),
    };
    texts.extend(value);
}

fn auth_of(doc: &Doc) -> Option<&AuthDoc> {
    match doc {
        Doc::Collection(doc) => doc.auth.as_ref(),
        Doc::Folder(doc) => doc.auth.as_ref(),
        Doc::Request(doc) => doc.auth.as_ref(),
        Doc::Environment(_) => None,
    }
}

/// Folder không có biến riêng.
fn variables_of(doc: &Doc) -> &[VariableDoc] {
    match doc {
        Doc::Collection(doc) => &doc.variables,
        _ => &[],
    }
}

/// Những phần của request được gửi đi. Tài liệu, ví dụ và body cất sẵn thì không.
fn sent_part(request: &RequestDoc, auth: Option<&AuthDoc>) -> Value {
    let mut value = serde_json::to_value(request).unwrap_or_default();
    if let Some(all) = value.as_object_mut() {
        for name in ["description", "savedBodies", "examples", "scripts"] {
            all.remove(name);
        }
        if let Some(auth) = auth {
            all.insert(
                "auth".into(),
                serde_json::to_value(auth).unwrap_or_default(),
            );
        }
    }
    value
}

fn strings(value: &Value, found: &mut Vec<String>) {
    match value {
        Value::String(text) => found.push(text.clone()),
        Value::Array(all) => all.iter().for_each(|one| strings(one, found)),
        Value::Object(all) => all.values().for_each(|one| strings(one, found)),
        _ => {}
    }
}

/// Phần nằm giữa từng cặp `{{` và `}}`.
fn braces(text: &str) -> impl Iterator<Item = &str> {
    text.split("{{")
        .skip(1)
        .filter_map(|rest| rest.split_once("}}"))
        .map(|(inner, _)| inner)
}
