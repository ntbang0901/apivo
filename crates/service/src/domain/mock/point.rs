//! Base addresses of requests, and environments pointing them at a mock.

use std::collections::BTreeMap;

use s1post_mock::Plan;
use s1post_store::{Doc, EnvironmentDoc, MockAddress, Place, StoreError, VariableDoc, Workspace};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{MockId, live::url};
use crate::{ApiError, AppEvent, app::App, ctx::Ctx};

/// The part before the path of a URL as written: `{{baseUrl}}` or `https://api.vn`.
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

/// Counts each base address of the requests inside.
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
    /// The address, or the variable name starting it.
    name: String,
    count: u32,
}

/// The most used first.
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

/// Variables starting addresses in the mock's collection.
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
    /// The base address variable requests use.
    variable: String,
    /// The current environment, so a new one still has its other variables.
    base: Option<String>,
}

#[derive(Serialize, TS)]
pub(super) struct Pointed {
    environment: String,
    name: String,
}

/// Creates a separate environment pointing at the mock, changing no existing value.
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
                // The mock port may have changed since the environment was created.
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

/// The running mock's port, if any.
fn running_port(ctx: &Ctx, mock: &str) -> Result<Option<(String, u16)>, ApiError> {
    let port = ctx.app.mocks().port(&ctx.space()?.id, mock);
    Ok(port.map(|port| (mock.to_owned(), port)))
}

/// The address the mock wrote. Other text means the user edited it and the mock leaves it.
fn is_ours(value: &str) -> bool {
    value
        .strip_prefix("http://localhost:")
        .is_some_and(|port| port.parse::<u16>().is_ok())
}

/// The text written in the environment file for the variable pointing at the mock.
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

/// When the mock runs on a port other than the environment says, this machine's local value points
/// at the real one, and is removed when no longer needed.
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

/// Quitting stops mocks before anyone removes fallback port addresses, so remove them on reopening.
/// Only the latest run's address: other text was set by the user.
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
            // Another window has this workspace open and the mock running, so the address is still
            // right.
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

/// Removes the local value pointing at a run's port.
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
