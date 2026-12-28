//! File bị sửa từ nơi khác trong lúc người dùng còn đang sửa: ghép lại, hoặc cho xem hai bản.

use s1post_runner::Redactor;
use s1post_store::{Doc, StoreError, as_yaml, merge_lines};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::{ApiError, ctx::Ctx, route::Route};

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("item.reconcile", reconcile),
        Route::new("item.compare", compare),
    ]
}

#[derive(Deserialize, TS)]
struct Reconcile {
    id: String,
    /// Bản trong file lúc người dùng bắt đầu sửa.
    base: Doc,
    mine: Doc,
}

#[derive(Serialize, TS)]
struct Reconciled {
    /// Đã ghép mọi thay đổi không đụng nhau. Chỗ đụng nhau thì giữ bản của người dùng.
    doc: Doc,
    /// Tên những phần hai bên sửa khác nhau. Trống là ghép xong, không phải hỏi ai.
    conflicts: Vec<String>,
    /// Bản đang nằm trong file.
    theirs: Doc,
    revision: String,
}

async fn reconcile(ctx: Ctx, params: Reconcile) -> Result<Reconciled, ApiError> {
    let Reconcile { id, base, mine } = params;
    let (theirs, revision) = ctx
        .files(move |files| {
            files.reload()?;
            let entry = files.get(&id)?;
            if let Some(problem) = &entry.problem {
                return Err(StoreError::Broken(problem.message.clone()));
            }
            Ok((entry.doc.as_ref().clone(), entry.revision.clone()))
        })
        .await?;
    let merged = merge_lines(&base, &mine, &theirs)?;
    Ok(Reconciled {
        doc: merged.doc,
        conflicts: merged.conflicts,
        theirs,
        revision,
    })
}

#[derive(Deserialize, TS)]
struct Compare {
    mine: Doc,
    theirs: Doc,
    /// Hiện cả giá trị bí mật gõ thẳng vào request.
    reveal: bool,
}

#[derive(Serialize, TS)]
struct Compared {
    /// Dạng YAML như trong file.
    mine: String,
    theirs: String,
    /// Có giá trị đang bị che.
    hidden: bool,
}

/// Dạng YAML của phần tử để đem so, và có giá trị nào đang bị che không.
pub(crate) fn shown(doc: &Doc, reveal: bool) -> Result<(String, bool), ApiError> {
    let open = as_yaml(doc)?;
    let covered = as_yaml(&cover(doc)?)?;
    let hidden = open != covered;
    Ok((if reveal { open } else { covered }, hidden))
}

async fn compare(_: Ctx, params: Compare) -> Result<Compared, ApiError> {
    let (mine, first) = shown(&params.mine, params.reveal)?;
    let (theirs, second) = shown(&params.theirs, params.reveal)?;
    Ok(Compared {
        mine,
        theirs,
        hidden: first || second,
    })
}

/// Bản đã che những giá trị trông như bí mật gõ thẳng vào.
pub(crate) fn cover(doc: &Doc) -> Result<Doc, serde_json::Error> {
    let mut value = serde_json::to_value(doc)?;
    cover_value(&mut value);
    serde_json::from_value(value)
}

/// [`cover`] trên nội dung đúng như trong file.
pub(crate) fn cover_value(value: &mut Value) {
    walk(value, "", &Redactor::new());
}

/// `place` là khóa đang chứa `value`.
fn walk(value: &mut Value, place: &str, redactor: &Redactor) {
    match value {
        Value::Object(map) if place == "auth" => {
            for (name, value) in map.iter_mut().filter(|(name, _)| *name != "type") {
                hide(value, |text| redactor.named(name, text));
            }
        }
        Value::Object(map) => {
            hide_row(map, place, redactor);
            for (key, value) in map.iter_mut() {
                walk(value, key, redactor);
            }
        }
        Value::Array(list) => list.iter_mut().for_each(|item| walk(item, place, redactor)),
        Value::String(_) if place == "url" => hide(value, |text| redactor.url(text)),
        Value::String(_) if place == "text" => hide(value, |text| redactor.body(text)),
        _ => {}
    }
}

/// Một dòng tên và giá trị: header, param, trường của form, biến.
fn hide_row(row: &mut Map<String, Value>, place: &str, redactor: &Redactor) {
    let Some(name) = row.get("name").and_then(Value::as_str).map(str::to_owned) else {
        return;
    };
    if let Some(value) = row.get_mut("value") {
        hide(value, |text| match place {
            "headers" | "metadata" => redactor.field(&name, text),
            _ => redactor.named(&name, text),
        });
    }
}

/// `{{biến}}` không phải là bí mật, và người dùng cần thấy nó để so hai bản.
fn hide(value: &mut Value, cover: impl Fn(&str) -> String) {
    if let Value::String(text) = value
        && !text.is_empty()
        && !(text.contains("{{") && text.contains("}}"))
    {
        *text = cover(text);
    }
}
