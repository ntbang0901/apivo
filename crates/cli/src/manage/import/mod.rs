//! `s1post import`: reads as the app does, can preview, writes straight into the workspace.

mod choose;
mod desk;
mod named;
mod report;

use std::{
    collections::BTreeSet,
    io::{self, IsTerminal},
    path::{self, Path},
    sync::Arc,
};

use anyhow::{Context, Result};
use s1post_http::{ClientConfig, ProxyConfig};
use s1post_shared::import::{
    Stop, environment_variables,
    gather::{self, ImportSource},
    plan::Plan,
    web::Downloader,
    writer::{ImportDone, Writer},
};
use s1post_store::Kind;
use serde_json::Value;

use self::desk::Desk;
use super::{
    find,
    out::Out,
    space::{Space, may_create_store},
};
use crate::{
    args::ImportArgs,
    fail::{Code, Fail},
    machine,
};
pub use choose::{GROUP, chosen};
pub use report::prefix;

pub async fn run(args: &ImportArgs, space: &mut Space, out: &Out) -> Result<u8> {
    let place = match &args.into {
        Some(key) => {
            let kinds = [Kind::Collection, Kind::Folder];
            let entry = find::item(&space.files, key, &kinds, "collection hay folder")?;
            Some(entry.id.clone())
        }
        None => None,
    };
    let mut plan = read(args, space).await?;
    if args.replace && place.is_none() {
        choose::aim_at_same_name(&mut plan, &space.files, args.name.as_deref())?;
    }
    if args.dry_run {
        return report::preview(args, space, &plan, out);
    }
    if let Some(name) = &args.name {
        named::only_one(&plan, &space.files, place.as_deref(), name)?;
    }
    let (done, skipped) = commit(
        space,
        &plan,
        place.as_deref(),
        args.replace,
        args.skip_secrets,
    )?;
    if let Some(name) = &args.name {
        named::rename(space, &done, name)?;
    }
    report::done(args, space, &plan, &done, &skipped, out)
}

/// Imports one file into the workspace, printing nothing. Secret values are left out without a store.
pub async fn quietly(space: &mut Space, source: &str) -> Result<Vec<Value>> {
    let names = environment_variables(&space.files);
    let sources = [source.to_owned()];
    let plan = gathered(&sources, ClientConfig::default(), true, names).await?;
    let skip_secrets = space.db()?.is_none() && !may_create_store();
    let done = commit(space, &plan, None, false, skip_secrets)?.0;
    let items = done.items.iter();
    let items = items.filter_map(|item| space.files.get(&item.id).ok());
    Ok(items.map(|entry| find::view(&space.files, entry)).collect())
}

/// Writes what was read into the workspace. Also returns the secret variables that were left out.
fn commit(
    space: &mut Space,
    plan: &Plan,
    place: Option<&str>,
    replace: bool,
    skip_secrets: bool,
) -> Result<(ImportDone, Vec<(String, String)>)> {
    let choices = choose::all(plan, &space.files, place, replace);
    if choices.is_empty() {
        return Err(nothing(plan).into());
    }
    let data = machine::data_dir()?;
    let workspace = match space.db()? {
        Some(db) => space.local_id(db)?.to_owned(),
        None => space.files.manifest().id.clone(),
    };
    let bin = s1post_shared::trash::folder(&data, &workspace);
    let mut desk = Desk::new(space, bin, skip_secrets);
    let mut writer = Writer::new(&mut desk);
    let written = writer.write(plan, &choices);
    let done = writer.done;
    if let Err(error) = written {
        let reverted = desk.revert();
        let mut message = error.to_string();
        if let Err(again) = reverted {
            message += &format!(". Could not undo what was already written: {again}");
        }
        if !skip_secrets && space.db()?.is_none() {
            message += ". Or add --skip-secrets to import without storing secret values";
        }
        return Err(Fail::new(Code::Refused, message).into());
    }
    let skipped = std::mem::take(&mut desk.skipped);
    Ok((done, skipped))
}

async fn read(args: &ImportArgs, space: &Space) -> Result<Plan> {
    let config = ClientConfig {
        extra_ca: args.ssl_extra_ca_certs.clone(),
        ..ClientConfig::default()
    };
    let names = environment_variables(&space.files);
    let plan = gathered(&args.sources, config, !args.insecure, names).await?;
    choose::read_as(plan, args.format.as_deref(), &args.option)
}

/// Tries reading a source, so nothing is created when the import is going to fail anyway.
pub async fn check(source: &str) -> Result<()> {
    let plan = read_loose(&[source.to_owned()], None).await?;
    match plan.rows.iter().any(|row| row.outcome.is_ok()) {
        true => Ok(()),
        false => Err(nothing(&plan).into()),
    }
}

/// Reads sources when there is no workspace yet to match against.
pub async fn read_loose(sources: &[String], format: Option<&str>) -> Result<Plan> {
    let config = ClientConfig::default();
    let plan = gathered(sources, config, true, BTreeSet::new()).await?;
    choose::read_as(plan, format, &[])
}

async fn gathered(
    typed: &[String],
    config: ClientConfig,
    verify: bool,
    names: BTreeSet<String>,
) -> Result<Plan> {
    let sources = sources(typed)?;
    let config = ClientConfig {
        proxy: ProxyConfig {
            from_environment: true,
            ..ProxyConfig::default()
        },
        ..config
    };
    let connect = || Ok(Downloader::new(config.clone(), verify));
    let stop = Arc::new(Stop::default());
    let found = gather::gather(&connect, sources, &stop).await?;
    Ok(Plan::read(String::new(), names, found, None, &stop)?)
}

fn sources(typed: &[String]) -> Result<Vec<ImportSource>> {
    if typed.iter().filter(|one| *one == "-").count() > 1 {
        return Err(Fail::usage("only one source can be read from stdin").into());
    }
    let source = |one: &String| {
        if one == "-" {
            if io::stdin().is_terminal() {
                return Err(
                    Fail::usage("\"-\" reads stdin: pipe into it or give a file name").into(),
                );
            }
            let text = io::read_to_string(io::stdin()).context("cannot read stdin")?;
            return Ok(text_source(text));
        }
        let looks_remote = one.contains("://") || one.starts_with("git@");
        Ok(match Path::new(one).exists() || !looks_remote {
            // Readers look for files next to the source, and a bare file name has no folder.
            true => ImportSource::Path {
                path: path::absolute(one)
                    .with_context(|| one.clone())?
                    .to_string_lossy()
                    .into_owned(),
            },
            false => text_source(one.clone()),
        })
    };
    typed.iter().map(source).collect()
}

fn text_source(text: String) -> ImportSource {
    ImportSource::Text {
        text,
        branch: None,
        folder: None,
    }
}

/// Nothing left to write: say why each source cannot be used.
pub fn nothing(plan: &Plan) -> Fail {
    let reasons: Vec<String> = plan
        .rows
        .iter()
        .filter_map(|row| {
            let error = row.outcome.as_ref().err()?;
            Some(format!("{}{error}", report::prefix(&row.name)))
        })
        .collect();
    let reason = match reasons.is_empty() {
        true => "no readable file found".to_owned(),
        false => reasons.join("\n"),
    };
    Fail::new(Code::Failed, format!("nothing was imported. {reason}"))
}
