//! Địa chỉ gốc của các request, và môi trường trỏ chúng vào mock.

use std::collections::BTreeMap;

use s1post_mock::Plan;
use s1post_store::{Doc, EnvironmentDoc, MockAddress, Place, StoreError, VariableDoc, Workspace};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{MockId, live::url};
use crate::{ApiError, AppEvent, ctx::Ctx};

/// Phần trước đường dẫn của một URL như người dùng viết: `{{baseUrl}}` hoặc `https://api.vn`.
pub(crate) fn bases_of(address: &str) -> Option<&str> {
    let address = address.trim();
    let start = address.find("://").map_or(0, |at| at + 3);
    let mut depth = 0;
    let mut end = address.len();
    for (at, letter) in address.char_indices().skip_while(|(at, _)| *at < start) {
        match letter {
            '{' => depth += 1,
            '}' => depth -= 1,
            '/' | '?' | '#' if depth <= 0 => {
                end = at;
                break;
            }
            _ => {}
        }
    }
    Some(&address[..end]).filter(|base| base.len() > start)
}

/// Địa chỉ gốc của mọi request bên trong, đếm mỗi loại.
fn count(files: &Workspace, id: &str, found: &mut BTreeMap<String, u32>) {
    let Ok(entry) = files.get(id) else { return };
    if let Doc::Request(request) = entry.doc.as_ref()
        && let Some(base) = bases_of(&request.url)
    {
        *found.entry(base.to_owned()).or_default() += 1;
    }
    for child in &entry.children {
        count(files, child, found);
    }
}

#[derive(Serialize, TS)]
pub(super) struct BaseAddress {
    /// Địa chỉ, hoặc tên biến ở đầu địa chỉ.
    name: String,
    count: u32,
}

/// Nhiều request dùng nhất đứng đầu.
fn ranked(found: impl IntoIterator<Item = (String, u32)>) -> Vec<BaseAddress> {
    let mut list: Vec<BaseAddress> = found
        .into_iter()
        .map(|(name, count)| BaseAddress { name, count })
        .collect();
    list.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
    list
}

#[derive(Deserialize, TS)]
pub(super) struct Targets {
    targets: Vec<String>,
}

pub(super) async fn bases(ctx: Ctx, params: Targets) -> Result<Vec<BaseAddress>, ApiError> {
    ctx.files(move |files| {
        let mut found = BTreeMap::new();
        for id in &params.targets {
            count(files, id, &mut found);
        }
        Ok(ranked(found))
    })
    .await
}

/// Những biến đứng đầu địa chỉ trong collection của mock.
pub(super) async fn addresses(ctx: Ctx, params: MockId) -> Result<Vec<BaseAddress>, ApiError> {
    ctx.files(move |files| {
        let collection = Plan::doc(files, &params.mock)
            .ok()
            .and_then(|doc| doc.collection.clone());
        let mut found = BTreeMap::new();
        if let Some(collection) = collection {
            count(files, &collection, &mut found);
        }
        let mut variables: BTreeMap<String, u32> = BTreeMap::new();
        for (base, times) in found {
            let name = base
                .strip_prefix("{{")
                .and_then(|rest| rest.split_once("}}"))
                .map(|(name, _)| name.to_owned());
            if let Some(name) = name {
                *variables.entry(name).or_default() += times;
            }
        }
        Ok(ranked(variables))
    })
    .await
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct Point {
    mock: String,
    /// Biến địa chỉ gốc mà request dùng.
    variable: String,
    /// Môi trường đang dùng, để môi trường mới vẫn có các biến khác của nó.
    base: Option<String>,
}

#[derive(Serialize, TS)]
pub(super) struct Pointed {
    environment: String,
    name: String,
}

/// Tạo môi trường riêng trỏ vào mock, không sửa giá trị của môi trường nào đang có.
pub(super) async fn point(ctx: Ctx, params: Point) -> Result<Pointed, ApiError> {
    let variable = params.variable.trim().to_owned();
    if variable.is_empty() || variable.contains(['{', '}']) {
        return Err(ApiError::refused(
            "tên biến địa chỉ không được trống và không có dấu ngoặc nhọn",
        ));
    }
    let port = running_port(&ctx, &params.mock)?;
    let pointed = ctx
        .files(move |files| {
            let doc = Plan::doc(files, &params.mock)
                .map_err(|error| StoreError::Refused(error.to_string()))?
                .clone();
            let old = doc.address.as_ref().filter(|address| {
                address.name == variable && files.get(&address.environment).is_ok()
            });
            if let Some(old) = old {
                return Ok(Pointed {
                    environment: old.environment.clone(),
                    name: files.get(&old.environment)?.doc.name().to_owned(),
                });
            }
            let base = params.base.filter(|id| files.get(id).is_ok());
            let name = format!("{} (mock)", doc.name);
            let environment = files.add(
                Doc::Environment(EnvironmentDoc {
                    name: name.clone(),
                    extends: base,
                    variables: vec![VariableDoc::new(&variable, url(doc.port))],
                    ..EnvironmentDoc::default()
                }),
                &Place::default(),
            )?;
            let mut changed = doc;
            changed.address = Some(MockAddress {
                environment: environment.clone(),
                name: variable,
            });
            files.save(&params.mock, Doc::Mock(Box::new(changed)), None)?;
            Ok(Pointed { environment, name })
        })
        .await?;
    if let Some((mock, port)) = port {
        follow_port(&ctx, &mock, Some(port)).await?;
    }
    Ok(pointed)
}

/// Cổng mock đang chạy, nếu có.
fn running_port(ctx: &Ctx, mock: &str) -> Result<Option<(String, u16)>, ApiError> {
    let port = ctx.app.mocks().port(&ctx.space()?.id, mock);
    Ok(port.map(|port| (mock.to_owned(), port)))
}

/// Mock chạy ở cổng khác cổng trong file thì giá trị riêng của máy này trỏ tới cổng thật, và bỏ đi
/// khi không còn cần.
pub(super) async fn follow_port(ctx: &Ctx, mock: &str, port: Option<u16>) -> Result<(), ApiError> {
    let id = mock.to_owned();
    let address = ctx
        .files(move |files| {
            Ok(Plan::doc(files, &id).ok().and_then(|doc| {
                let address = doc.address.clone()?;
                files.get(&address.environment).ok()?;
                Some((address, doc.port))
            }))
        })
        .await?;
    let Some((address, saved)) = address else {
        return Ok(());
    };
    let space = ctx.space()?;
    let (environment, name) = (&address.environment, &address.name);
    match port.filter(|port| *port != saved) {
        Some(port) => {
            let value = Value::from(url(port));
            ctx.db()
                .set_local_value(&space.id, environment, name, Some(&value))?;
        }
        None => ctx.db().forget_local_value(&space.id, environment, name)?,
    }
    ctx.emit(AppEvent::ValuesChanged {
        scopes: vec![address.environment],
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::bases_of;

    #[test]
    fn the_base_is_everything_before_the_path() {
        for (address, base) in [
            ("{{baseUrl}}/a", Some("{{baseUrl}}")),
            ("{{host}}:8080/a/b", Some("{{host}}:8080")),
            ("https://api.vn/v1/x?a=1", Some("https://api.vn")),
            ("http://localhost:3000", Some("http://localhost:3000")),
            ("api.vn?x=1", Some("api.vn")),
            ("/chi-duong-dan", None),
            ("", None),
        ] {
            assert_eq!(bases_of(address), base, "{address}");
        }
    }
}
