//! Địa chỉ gốc của các request, và môi trường trỏ chúng vào mock.

use std::collections::BTreeMap;

use s1post_mock::Plan;
use s1post_store::{Doc, EnvironmentDoc, MockAddress, Place, StoreError, VariableDoc, Workspace};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{MockId, live::url};
use crate::{ApiError, AppEvent, app::App, ctx::Ctx};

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
            "the address variable name cannot be empty or contain braces",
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
                // Cổng của mock có thể đã đổi từ lúc tạo môi trường.
                rewrite(files, old, &url(doc.port))?;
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

/// Địa chỉ do mock ghi ra. Chữ khác là người dùng đã tự sửa thì mock không đè lên.
fn is_ours(value: &str) -> bool {
    value
        .strip_prefix("http://localhost:")
        .is_some_and(|port| port.parse::<u16>().is_ok())
}

/// Chữ ghi trong file của môi trường cho biến trỏ vào mock.
fn written<'a>(files: &'a Workspace, address: &MockAddress) -> Option<&'a str> {
    let entry = files.get(&address.environment).ok()?;
    let Doc::Environment(environment) = entry.doc.as_ref() else {
        return None;
    };
    let variables = environment.variables.iter();
    let mut found = variables.filter(|one| one.name == address.name);
    found.next()?.value.as_ref()?.as_str()
}

fn rewrite(files: &mut Workspace, address: &MockAddress, url: &str) -> Result<(), StoreError> {
    if !written(files, address).is_some_and(|old| old != url && is_ours(old)) {
        return Ok(());
    }
    let mut doc = files.get(&address.environment)?.doc.as_ref().clone();
    if let Doc::Environment(environment) = &mut doc {
        for variable in &mut environment.variables {
            if variable.name == address.name {
                variable.value = Some(Value::from(url));
            }
        }
        files.save(&address.environment, doc, None)?;
    }
    Ok(())
}

/// Mock chạy ở cổng khác chữ ghi trong môi trường thì giá trị riêng của máy này trỏ tới cổng thật, và
/// bỏ đi khi không còn cần.
pub(super) async fn follow_port(ctx: &Ctx, mock: &str, port: Option<u16>) -> Result<(), ApiError> {
    let id = mock.to_owned();
    let found = ctx
        .files(move |files| {
            Ok(Plan::doc(files, &id).ok().and_then(|doc| {
                let address = doc.address.clone()?;
                files.get(&address.environment).ok()?;
                let written = written(files, &address).map(str::to_owned);
                Some((address, written))
            }))
        })
        .await?;
    let Some((address, written)) = found else {
        return Ok(());
    };
    let space = &ctx.space()?.id;
    let is_ours = written.as_deref().is_none_or(is_ours);
    let other = port
        .map(url)
        .filter(|url| is_ours && written.as_deref() != Some(url.as_str()));
    match other {
        Some(url) => {
            let value = Value::from(url);
            let (environment, name) = (&address.environment, &address.name);
            ctx.db()
                .set_local_value(space, environment, name, Some(&value))?;
            ctx.app.mocks().pointed(space, mock, address.clone());
            ctx.emit(AppEvent::ValuesChanged {
                scopes: vec![address.environment],
            });
        }
        None => forget(&ctx.app, space, address),
    }
    Ok(())
}

/// Thoát app là mock tắt mà không ai kịp gỡ địa chỉ của cổng dự phòng, nên lúc mở lại workspace thì
/// gỡ. Chỉ gỡ đúng địa chỉ của lần chạy gần nhất: chữ khác là người dùng tự đặt.
pub(crate) async fn forget_stale(ctx: &Ctx) -> Result<(), ApiError> {
    let pointed = ctx
        .files(|files| {
            let docs = files.mocks().iter();
            let docs = docs.filter_map(|id| Some((id, Plan::doc(files, id).ok()?)));
            Ok(docs
                .filter_map(|(id, doc)| Some((id.clone(), doc.address.clone()?)))
                .collect::<Vec<_>>())
        })
        .await?;
    if pointed.is_empty() {
        return Ok(());
    }
    ctx.blocking(move |ctx| {
        let space = &ctx.space()?.id;
        for (mock, address) in pointed {
            // Cửa sổ khác đã mở workspace này và mock đang chạy thì địa chỉ còn đúng.
            if ctx.app.mocks().port(space, &mock).is_some() {
                continue;
            }
            let runs = ctx.db().mock_runs(space, Some(&mock))?;
            let Some(last) = runs.iter().find(|run| run.source == "app") else {
                continue;
            };
            let own = ctx
                .db()
                .local_value(space, &address.environment, &address.name)?;
            if own.flatten() == Some(Value::from(url(last.port))) {
                forget(&ctx.app, space, address);
            }
        }
        Ok(())
    })
    .await
}

/// Bỏ giá trị riêng đã trỏ vào cổng của một lần chạy.
pub(super) fn forget(app: &App, workspace: &str, address: MockAddress) {
    let gone = app
        .db()
        .forget_local_value(workspace, &address.environment, &address.name);
    if let Err(error) = gone {
        app.diary()
            .note(&format!("could not remove the mock address: {error}"));
    }
    let scopes = vec![address.environment];
    app.emit(
        Some(workspace.to_owned()),
        AppEvent::ValuesChanged { scopes },
    );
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
