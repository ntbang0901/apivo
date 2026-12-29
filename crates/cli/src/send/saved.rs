//! `apivo send <item>`: sends a saved request with the variables, cookies and vault the app uses.

use std::{env, path, path::Path, sync::Arc};

use anyhow::{Context, Result, bail};
use apivo_cookies::Jar;
use apivo_core::{Scope, Scopes};
use apivo_local::Db;
use apivo_model::{Collection, Item, Node};
use apivo_shared::{
    values::{Layer, Values},
    workspace::{local_id, real},
};
use apivo_store::{Doc, Entry, Kind, Workspace, scope_from_environment};
use serde_json::Value;

use super::request;
use crate::{
    args::{Common, SendArgs},
    fail::Fail,
    load,
    manage::{find, out::Out, space},
    unreviewed, vault, workspace,
};

/// The item kinds the typed text may point at.
const SENDABLE: [Kind; 3] = [Kind::Request, Kind::WebSocket, Kind::Grpc];
/// The key under which the app keeps a workspace's selected environment.
const CHOSEN: &str = "environment";
const METHODS: [&str; 7] = ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"];
/// Methods that HTTP says change nothing on the server, so the app does not ask again.
const SAFE: [&str; 4] = ["GET", "HEAD", "OPTIONS", "TRACE"];

pub struct Saved {
    pub collection: Collection,
    /// ID of the request in `collection`.
    pub target: String,
    pub space: Arc<Workspace>,
    /// Variables of the workspace environments, without what was typed on the command line.
    pub environment: Scope,
    pub globals: Scope,
    /// The question that must be agreed to before sending.
    careful: Option<String>,
    /// The environment selected in the app was used because there was no `-e`.
    pub implied: Option<String>,
    store: Option<(Db, String)>,
}

/// `None` when the typed text is a URL. The `-e` values naming workspace environments are taken out of
/// `args`, leaving only outside files.
pub fn find(args: &mut SendArgs) -> Result<Option<Saved>> {
    let Some((typed_method, key, files)) = lookup(args)? else {
        return Ok(None);
    };
    let entry = find::item(&files, &key, &SENDABLE, "request")?;
    let unable = match entry.kind {
        Kind::WebSocket => Some("a WebSocket item, which the command line cannot connect yet"),
        Kind::Grpc => Some("a gRPC request, which the command line cannot call yet"),
        _ => None,
    };
    if let Some(what) = unable {
        let name = entry.doc.name();
        return Err(Fail::usage(format!("\"{name}\" is {what}. Open it in the app")).into());
    }
    if let Some(problem) = &entry.problem {
        bail!("{}: {}", entry.path.display(), problem.message);
    }
    let lineage = files.lineage(&entry.id);
    let top = lineage
        .last()
        .context("the request is no longer in the workspace")?;
    let target = entry.id.clone();
    let method = typed_method.or_else(|| args.method.clone());
    let mut collection = workspace::with_local_values(&files, &files.tree(&top.id)?)?;
    unreviewed::refuse(&files, &collection, std::slice::from_ref(&target))?;

    let db = match vault::open()? {
        Some(db) => Some(db),
        None if space::may_create_store() => Some(vault::open_or_create()?),
        None => None,
    };
    let store = match db {
        Some(db) => {
            let id = local_id(&db, &files)?;
            Some((db, id))
        }
        None => None,
    };
    let stack = |layers: &[Layer]| -> Result<Scope> {
        Ok(match &store {
            Some((db, workspace)) => Values { db, workspace }.stack(layers)?,
            None => load::merge(layers.iter().map(|layer| plain(&files, &layer.id))),
        })
    };

    let mut chosen = vec![];
    let mut outside = vec![];
    for typed in std::mem::take(&mut args.variables.environment) {
        let found = find::lookup(&files, &typed.to_string_lossy(), &[Kind::Environment]);
        match found.as_slice() {
            [only] => chosen.push(only.id.clone()),
            // An environment file or link from Postman is read as when sending a typed URL.
            [] if typed.exists() || typed.to_string_lossy().contains("://") => outside.push(typed),
            _ => {
                let key = typed.to_string_lossy();
                let entry = find::item(&files, &key, &[Kind::Environment], "environment")?;
                chosen.push(entry.id.clone());
            }
        }
    }
    let mut implied = None;
    if chosen.is_empty()
        && outside.is_empty()
        && let Some((db, workspace)) = &store
        && let Some(Value::String(id)) = db.state(workspace, CHOSEN)?
        && let Ok(entry) = files.get(&id)
    {
        implied = Some(entry.doc.name().to_owned());
        chosen.push(id);
    }
    args.variables.environment = outside;

    let mut environments = vec![];
    for id in &chosen {
        environments.push(stack(&Layer::environments(&files, id))?);
    }
    let mut environment = load::merge(environments);
    // Script writes are only saved when there is exactly one place to write to.
    environment.id = match (chosen.as_slice(), args.variables.environment.is_empty()) {
        ([only], true) => Some(only.clone()),
        _ => None,
    };
    let globals = match args.variables.globals {
        Some(_) => Scope::default(),
        None => stack(&[Layer::globals(&files)])?,
    };

    let method_now = {
        let item = item(&mut collection.nodes, &target).context("this request cannot be sent")?;
        let now = method.as_deref().unwrap_or(&item.request.method);
        now.to_ascii_uppercase()
    };
    let careful = chosen
        .iter()
        .filter_map(|id| files.get(id).ok())
        .find_map(|entry| asks(entry, &method_now))
        // Only building the request does not touch the server.
        .filter(|_| !args.network.dry_run);

    if args.network.working_dir.is_none() {
        // Files of a saved request are relative to the workspace, typed ones to the current folder.
        absolute_files(args)?;
        args.network.working_dir = Some(files.root().to_owned());
    }
    args.method = method;
    Ok(Some(Saved {
        collection,
        target,
        space: Arc::new(files),
        environment,
        globals,
        careful,
        implied,
        store,
    }))
}

/// Whether the typed text points at a saved request, and in which workspace.
fn lookup(args: &SendArgs) -> Result<Option<(Option<String>, String, Workspace)>> {
    let (method, key) = match args.target.as_slice() {
        [method, key] => (Some(method.clone()), key.clone()),
        [only] => (None, only.clone()),
        _ => return Ok(None),
    };
    let chosen = args.workspace.as_deref();
    let is_file = Path::new(&key).is_file();
    let is_address = key.contains("://") || key.starts_with(':') || key.starts_with("{{");
    if is_address && !is_file {
        return Ok(None);
    }
    if chosen.is_none() && !is_file {
        let here = env::current_dir().context("cannot determine the current folder")?;
        if space::root_from(&here).is_none() {
            return Ok(None);
        }
    }
    // A broken workspace must not block sending a typed URL.
    let is_host = key
        .split('/')
        .next()
        .is_some_and(|host| host.contains(['.', ':']));
    let files = match space::open(chosen, Some(&key)) {
        Ok(space) => space.files,
        Err(_) if chosen.is_none() && !is_file && is_host => return Ok(None),
        Err(error) => return Err(error),
    };
    let exists = |key: &str| !find::lookup(&files, key, &SENDABLE).is_empty();
    if exists(&key) {
        return Ok(Some((method, key, files)));
    }
    let split = key.split_once(' ').filter(|(first, _)| {
        method.is_none() && METHODS.iter().any(|one| first.eq_ignore_ascii_case(one))
    });
    if let Some((first, rest)) = split {
        let rest = rest.trim();
        return Ok(match exists(rest) {
            true => Some((Some(first.to_owned()), rest.to_owned(), files)),
            false => None,
        });
    }
    // A name with spaces or accented letters is not a short URL, so report it as not found.
    let host = key.split('/').next().unwrap_or_default();
    let looks_like_name = key.contains(' ') || (!host.is_ascii() && !host.contains('.'));
    let meant_saved = chosen.is_some() || is_file || looks_like_name;
    Ok(meant_saved.then_some((method, key, files)))
}

fn plain(files: &Workspace, id: &str) -> Scope {
    match files.get(id).map(|entry| entry.doc.as_ref()) {
        Ok(Doc::Environment(doc)) => scope_from_environment(Some(id), doc),
        _ => Scope::default(),
    }
}

/// The question the app also asks before sending to a production environment.
fn asks(entry: &Entry, method: &str) -> Option<String> {
    let Doc::Environment(doc) = entry.doc.as_ref() else {
        return None;
    };
    let risky = doc.careful && doc.confirm_changes && !SAFE.contains(&method);
    risky.then(|| {
        format!(
            "{} is a production environment, and {method} can change data on the server. Send anyway?",
            doc.name
        )
    })
}

fn item<'a>(nodes: &'a mut [Node], id: &str) -> Option<&'a mut Item> {
    nodes.iter_mut().find_map(|node| match node {
        Node::Item(found) => (found.id.as_deref() == Some(id)).then_some(&mut **found),
        Node::Folder(folder) => item(&mut folder.nodes, id),
    })
}

fn absolute_files(args: &mut SendArgs) -> Result<()> {
    let absolute = |value: &str| -> Result<String> {
        match value
            .strip_prefix('@')
            .filter(|rest| !rest.starts_with('@'))
        {
            Some(file) => Ok(format!("@{}", path::absolute(file)?.display())),
            None => Ok(value.to_owned()),
        }
    };
    if let Some(body) = &mut args.body {
        *body = absolute(body)?;
    }
    for cell in &mut args.form {
        if let Some((name, value)) = cell.split_once('=') {
            *cell = format!("{name}={}", absolute(value)?);
        }
    }
    Ok(())
}

impl Saved {
    pub async fn confirm(&self, yes: bool) -> Result<()> {
        let Some(question) = &self.careful else {
            return Ok(());
        };
        let common = Common {
            yes,
            ..Common::default()
        };
        Out::new(&common).confirm(question).await
    }

    /// The collection with what was typed on the command line applied.
    pub fn collection(&self, args: &SendArgs, stdin: impl std::io::Read) -> Result<Collection> {
        let mut collection = self.collection.clone();
        let item =
            item(&mut collection.nodes, &self.target).context("this request cannot be sent")?;
        request::overlay(item, args.method.as_deref(), args, stdin)?;
        Ok(collection)
    }

    /// The cookies the app holds for this workspace, with the text read so saving knows what changed.
    pub fn cookies(&self) -> Result<Option<(Jar, String)>> {
        let Some((db, workspace)) = &self.store else {
            return Ok(None);
        };
        let kept = db.cookies(workspace)?.unwrap_or_default();
        Ok(Some((read_jar(&kept), kept)))
    }

    /// Keeps cookies and the variables scripts changed, so the next send and the app see them.
    pub fn keep(&self, before: &Scopes, after: &Scopes, jar: Option<(&Jar, &str)>) -> Result<()> {
        let Some((db, workspace)) = &self.store else {
            let changed = before.environment.values != after.environment.values
                || before.globals.values != after.globals.values
                || before.collection.values != after.collection.values;
            let cookies = jar.is_some_and(|(jar, _)| !jar.all().is_empty());
            let lost = match (changed, cookies) {
                (true, true) => {
                    "the variables a script just set and the cookies the server just set"
                }
                (true, false) => "the variables a script just set",
                (false, true) => "the cookies the server just set",
                (false, false) => return Ok(()),
            };
            crate::note(&format!(
                "Note: this machine has no app store yet, so {lost} were not kept. Set APIVO_DATA to create one"
            ));
            return Ok(());
        };
        // The app opening this folder has to see what was just stored.
        if db.workspace(workspace)?.is_none() {
            let manifest = self.space.manifest();
            let root = real(self.space.root());
            db.remember_workspace(
                workspace,
                &manifest.id,
                &root.to_string_lossy(),
                &manifest.name,
            )?;
        }
        if let Some((jar, read)) = jar {
            // The app may have written this store while the request was running.
            let now = db.cookies(workspace)?.unwrap_or_default();
            jar.rebase(&read_jar(read), &read_jar(&now));
            db.save_cookies(workspace, &jar.to_json())?;
        }
        let values = Values { db, workspace };
        values.keep(before, after)?;
        Ok(())
    }
}

/// A broken cookie store starts over empty, as in the app.
fn read_jar(kept: &str) -> Jar {
    Jar::from_json(kept).unwrap_or_default()
}
