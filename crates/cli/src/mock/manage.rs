//! `s1post mock list` and `get`.

use std::{
    env,
    io::{self, Write},
    path::Path,
};

use anyhow::{Context, Result};
use s1post_mock::{Plan, code_endpoints, running, running::Running};
use s1post_store::{Doc, MockAnswers, MockDoc, Workspace};
use serde_json::{Value, json};

use super::{find, locate, say, scopes};
use crate::{
    args::{GetMockArgs, ListMocksArgs, NetworkArgs, VariableArgs},
    load::Loader,
    machine, network, problem,
    serving::real,
    workspace,
};

/// Refused although the command is well formed: exits with code 1.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct Declined(pub String);

/// With `--json` errors are JSON too, on stderr, so calling programs can read them.
pub fn report(is_json: bool, done: Result<()>) -> Result<u8> {
    let Err(error) = done else { return Ok(0) };
    let code = if error.is::<Declined>() { 1 } else { 2 };
    if !is_json && code == 2 {
        return Err(error);
    }
    let message = problem::explain(&error);
    let line = if is_json {
        json!({ "error": message, "code": code }).to_string()
    } else {
        format!("Error: {message}")
    };
    let _ = writeln!(io::stderr(), "{line}");
    Ok(code)
}

/// The workspace holding the current folder.
pub fn here() -> Result<Workspace> {
    let here = env::current_dir()?;
    let root = workspace::root_of(&here).context("run this inside an s1post workspace")?;
    Workspace::open(root).with_context(|| root.display().to_string())
}

/// A mock by name, ID or path, with the workspace holding it.
pub fn open(wanted: &str) -> Result<(Workspace, String)> {
    if Path::new(wanted).exists() {
        let (root, id) = locate(wanted)?;
        let space = Workspace::open(&root).with_context(|| root.display().to_string())?;
        return Ok((space, id));
    }
    let space = here()?;
    let id = find(&space, wanted)?;
    Ok((space, id))
}

/// Where this mock is running, in the app or on the command line.
pub async fn running_of(root: &Path, mock: &str) -> Result<Vec<Running>> {
    let data = machine::data_dir()?;
    let mut all = running::all(&data).await;
    all.retain(|one| one.mock == mock && real(&one.workspace) == real(root));
    Ok(all)
}

fn shown_running(found: &[Running]) -> Value {
    found.first().map_or(Value::Null, |one| {
        json!({
            "port": one.port,
            "url": format!("http://localhost:{}", one.port),
            "pid": one.pid,
            "inApp": !one.command,
        })
    })
}

fn answers(doc: &MockDoc) -> &'static str {
    match doc.answers {
        MockAnswers::Examples => "examples",
        MockAnswers::Code => "code",
    }
}

async fn listed(space: &Workspace) -> Result<Vec<Value>> {
    let mut all = vec![];
    for id in space.mocks() {
        let entry = space.get(id)?;
        let Doc::Mock(doc) = entry.doc.as_ref() else {
            continue;
        };
        let running = running_of(space.root(), id).await?;
        all.push(json!({
            "id": id,
            "name": doc.name,
            "port": doc.port,
            "answers": answers(doc),
            "path": entry.path.parent(),
            "running": shown_running(&running),
        }));
    }
    Ok(all)
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}

pub async fn list(args: ListMocksArgs) -> Result<u8> {
    let done = async {
        let all = listed(&here()?).await?;
        if args.json {
            say(&Value::Array(all).to_string());
            return Ok(());
        }
        if all.is_empty() {
            say("This workspace has no mocks yet. Generate one with: s1post mock generate");
        }
        for one in all {
            let kind = match text(&one, "answers") {
                "code" => "code",
                _ => "examples",
            };
            let state = match one["running"]["port"].as_u64() {
                Some(port) => format!("running on port {port}"),
                None => format!("stopped, port {}", one["port"]),
            };
            say(&format!("{}  ({kind}, {state})", text(&one, "name")));
        }
        Ok(())
    };
    report(args.json, done.await)
}

/// The routes a scenario answers.
async fn addresses(
    space: &Workspace,
    id: &str,
    doc: &MockDoc,
) -> Result<Vec<(String, Vec<Value>)>> {
    let address = |method: &str, path: &str| json!({ "method": method, "path": path });
    if doc.answers == MockAnswers::Code {
        let declared = code_endpoints(doc);
        return Ok(doc
            .scenarios
            .iter()
            .map(|scenario| {
                let own = format!("{}.js", scenario.name);
                let found = declared
                    .iter()
                    .filter(|one| one.file == own || one.file.starts_with("lib/"));
                let found = found.map(|one| address(&one.method, &one.path));
                (scenario.name.clone(), found.collect())
            })
            .collect());
    }
    let loader = Loader::new(network::client(&NetworkArgs::default())?, true);
    let (scopes, _) = scopes(space, id, &VariableArgs::default(), &loader).await?;
    let found: Vec<Value> = match Plan::read(space, id, &scopes) {
        Ok(plan) => {
            let endpoints = plan.endpoints();
            let all = endpoints.iter();
            all.map(|one| address(&one.method, &one.path)).collect()
        }
        // With no collection chosen there are no routes yet; the rest still shows.
        Err(_) => vec![],
    };
    Ok(doc
        .scenarios
        .iter()
        .map(|scenario| (scenario.name.clone(), found.clone()))
        .collect())
}

pub async fn get(args: GetMockArgs) -> Result<u8> {
    let done = async {
        let (space, id) = open(&args.mock)?;
        let doc = Plan::doc(&space, &id)?.clone();
        let running = running_of(space.root(), &id).await?;
        let collection = doc.collection.as_deref();
        let collection = collection.and_then(|id| space.get(id).ok());
        let collection = collection.map(|entry| entry.doc.name().to_owned());
        let scenarios: Vec<Value> = addresses(&space, &id, &doc)
            .await?
            .into_iter()
            .map(|(name, endpoints)| {
                let is_default = doc.default_scenario().is_some_and(|one| one.name == name);
                json!({ "name": name, "default": is_default, "endpoints": endpoints })
            })
            .collect();
        let source = doc.from.as_ref().map(|from| {
            json!({ "kind": from.kind, "ref": from.source, "mode": from.mode, "sync": from.sync })
        });
        let found = json!({
            "id": id,
            "name": doc.name,
            "path": space.get(&id)?.path.parent(),
            "port": doc.port,
            "answers": answers(&doc),
            "collection": collection,
            "source": source,
            "scenarios": scenarios,
            "running": shown_running(&running),
        });
        if args.json {
            say(&found.to_string());
            return Ok(());
        }
        say(&doc.name);
        match found["running"]["url"].as_str() {
            Some(url) => say(&format!("  running at {url}")),
            None => say(&format!("  stopped, port {}", doc.port)),
        }
        if let Some(name) = found["collection"].as_str() {
            say(&format!("  collection: {name}"));
        }
        if let Some(from) = &doc.from
            && !from.source.is_empty()
            && Some(&from.source) != doc.collection.as_ref()
        {
            say(&format!(
                "  generated from: {}",
                from.source.replace('\n', ", ")
            ));
        }
        for scenario in found["scenarios"].as_array().into_iter().flatten() {
            say(&format!("  scenario {}", text(scenario, "name")));
            for one in scenario["endpoints"].as_array().into_iter().flatten() {
                say(&format!(
                    "    {:7} {}",
                    text(one, "method"),
                    text(one, "path")
                ));
            }
        }
        Ok(())
    };
    report(args.json, done.await)
}
