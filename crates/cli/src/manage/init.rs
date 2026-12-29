//! `apivo init` and `apivo status`: set up a workspace in an existing repo, and show how ready the repo
//! is.

mod note;

use std::{
    env, fs,
    io::{self, IsTerminal, Read},
    path::{self, Path, PathBuf},
};

use anyhow::{Context, Result};
use apivo_core::plural;
use apivo_git::Git;
use apivo_shared::workspace::real;
use apivo_store::Workspace;
use serde_json::{Value, json};

use super::{
    find, import,
    out::Out,
    space::{self, HOME_IN_REPO, Space},
    workspace,
};
use crate::{
    args::{InitArgs, StatusArgs},
    ask::{Answer, line},
    fail::{Code, Fail},
    vault,
};

/// Folders that never hold the project's own API description.
const SKIPPED: [&str; 7] = [
    "node_modules",
    "target",
    "vendor",
    "dist",
    "build",
    "out",
    HOME_IN_REPO,
];
const DEPTH: usize = 3;
/// Reading this much of a file is enough to tell whether it is an API description.
const HEAD: u64 = 4096;

pub async fn init(args: &InitArgs, out: &Out) -> Result<u8> {
    let here = env::current_dir().context("cannot determine the current folder")?;
    let project = match &args.dir {
        Some(dir) => path::absolute(dir).with_context(|| dir.display().to_string())?,
        None => real(&here),
    };
    if project.is_file() {
        return Err(Fail::usage(format!(
            "{} is a file; a folder is needed",
            project.display()
        ))
        .into());
    }
    let existing = existing(&project);
    let target = match &existing {
        Some(root) => root.clone(),
        // The user pointed at the right place, or there is nothing there to mix with.
        None if args.dir.is_some() || is_bare(&project) => project.clone(),
        None => project.join(HOME_IN_REPO),
    };
    let mut unread = vec![];
    let spec = match (&existing, args.no_spec, &args.spec) {
        (_, true, _) => None,
        (_, _, Some(file)) => Some(path::absolute(file)?),
        // An existing workspace gets no automatic import, or running again would add a copy.
        (Some(_), ..) => None,
        (None, ..) => only_spec(&project, &mut unread)?,
    };
    if let Some(spec) = &spec
        && !spec.is_file()
    {
        return Err(Fail::not_found(format!("file {} not found", spec.display())).into());
    }
    if let Some(spec) = &spec
        && existing.is_none()
    {
        import::check(&spec.display().to_string())
            .await
            .context("cannot read the API description, so nothing was created")?;
    }
    if !unread.is_empty() {
        let names: Vec<_> = unread
            .iter()
            .map(|path| {
                let path = path.strip_prefix(&project).unwrap_or(path);
                path.display().to_string()
            })
            .collect();
        out.note(&format!(
            "Found an AsyncAPI description ({}), but apivo cannot read this format yet, so it is not imported",
            names.join(", ")
        ));
    }
    let name = match &args.name {
        Some(name) => find::normal(name),
        None => workspace::folder_title(&project),
    };
    if name.is_empty() {
        return Err(Fail::usage("a workspace needs a name").into());
    }
    let root = Git::repo_of(&project).unwrap_or_else(|| project.clone());
    let note_file = note::file(&root);

    if args.dry_run {
        let wants_note = args.agent_note || args.yes_to_note();
        let json = json!({
            "dryRun": true,
            "workspace": target.display().to_string(),
            "created": existing.is_none(),
            "spec": spec.as_ref().map(|spec| spec.display().to_string()),
            "agentNote": wants_note.then(|| note_file.display().to_string()),
        });
        out.emit(&json, || {
            let mut lines = vec![match existing {
                Some(_) => format!("There is already a workspace at {}", target.display()),
                None => format!("Would create workspace \"{name}\" at {}", target.display()),
            }];
            if let Some(spec) = &spec {
                lines.push(format!("Would import {}", spec.display()));
            }
            if wants_note {
                lines.push(format!(
                    "Would write instructions to {}",
                    note_file.display()
                ));
            }
            lines.push("Nothing was written. Remove --dry-run to apply the changes".to_owned());
            lines.join("\n")
        })?;
        return Ok(0);
    }

    let mut opened = match &existing {
        Some(root) => space::edit_at(root)?,
        None => Space::of(workspace::start(&target, &name)?),
    };
    let imported = match &spec {
        Some(spec) => import::quietly(&mut opened, &spec.display().to_string())
            .await
            .with_context(|| {
                format!(
                    "created the workspace at {} but could not import the API description",
                    target.display()
                )
            })?,
        None => vec![],
    };
    let wrote = wants_note(args, out, &note_file).await?;
    if wrote {
        note::write(&note_file, &root, opened.files.root())?;
    }

    let target = real(opened.files.root()).display().to_string();
    let json = json!({
        "workspace": target,
        "created": existing.is_none(),
        "spec": spec.as_ref().map(|spec| spec.display().to_string()),
        "imported": imported,
        "agentNote": wrote.then(|| note_file.display().to_string()),
    });
    out.emit(&json, || {
        let mut lines = vec![match existing {
            Some(_) => format!("A workspace already exists at {target}"),
            None => format!("Created workspace \"{name}\" at {target}"),
        }];
        if let Some(spec) = &spec {
            lines.push(format!("Imported {}", spec.display()));
        }
        if wrote {
            lines.push(format!("Wrote instructions to {}", note_file.display()));
        }
        lines.join("\n")
    })?;
    if !wrote && !args.no_agent_note && !note::has(&note_file) {
        out.note("Add --agent-note to write instructions for coding agents");
    }
    Ok(0)
}

impl InitArgs {
    /// `--yes` also agrees to writing the instructions.
    fn yes_to_note(&self) -> bool {
        self.common.yes && !self.no_agent_note
    }
}

async fn wants_note(args: &InitArgs, out: &Out, file: &Path) -> Result<bool> {
    if args.no_agent_note {
        return Ok(false);
    }
    if args.agent_note || args.yes_to_note() {
        return Ok(true);
    }
    if out.json || !io::stdin().is_terminal() || note::has(file) {
        return Ok(false);
    }
    let question = format!(
        "Write a few lines of instructions for coding agents into {}? [y/N] ",
        file.display()
    );
    let answer = line(&question).await;
    Ok(matches!(answer, Answer::Typed(text) if crate::ask::agreed(&text)))
}

/// The workspace already in this folder, or in its `apivo/`.
fn existing(project: &Path) -> Option<PathBuf> {
    let mut places = [project.to_owned()]
        .into_iter()
        .chain(space::homes(project));
    places.find(|dir| Workspace::is_workspace(dir))
}

/// A folder holding nothing but hidden files such as `.git`.
fn is_bare(dir: &Path) -> bool {
    let visible = |entry: fs::DirEntry| !entry.file_name().to_string_lossy().starts_with('.');
    dir.read_dir()
        .map_or(true, |entries| !entries.flatten().any(visible))
}

/// The project's only API description file. With several, the user has to choose. `unread` receives
/// descriptions that were found but cannot be imported yet.
fn only_spec(project: &Path, unread: &mut Vec<PathBuf>) -> Result<Option<PathBuf>> {
    let mut found = vec![];
    specs(project, 0, &mut found);
    found.sort();
    let (events, mut found): (Vec<_>, Vec<_>) = found
        .into_iter()
        .partition(|path| declares(path, &["asyncapi"]));
    unread.extend(events);
    match found.len() {
        0 => Ok(None),
        1 => Ok(found.pop()),
        _ => {
            let shown: Vec<_> = found
                .iter()
                .map(|path| {
                    let path = path.strip_prefix(project).unwrap_or(path);
                    format!("  {}", path.display())
                })
                .collect();
            let mut fail = Fail::new(
                Code::Ambiguous,
                format!(
                    "found several API descriptions; pick one with --spec <FILE> or add \
                     --no-spec:\n{}",
                    shown.join("\n")
                ),
            );
            let matches = found.iter().map(|path| json!(path.display().to_string()));
            fail.matches = matches.collect();
            Err(fail.into())
        }
    }
}

fn specs(dir: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    let Ok(entries) = dir.read_dir() else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        // Links are not followed, to avoid loops and leaving the project.
        if name.starts_with('.') || kind.is_symlink() {
            continue;
        }
        let path = entry.path();
        if kind.is_dir() {
            if depth < DEPTH && !SKIPPED.contains(&name.as_str()) {
                specs(&path, depth + 1, found);
            }
        } else if is_spec(&path) {
            found.push(path);
        }
    }
}

fn is_spec(path: &Path) -> bool {
    let extension = path.extension().and_then(|end| end.to_str());
    let extension = extension.unwrap_or_default();
    ["raml", "wsdl"]
        .iter()
        .any(|one| extension.eq_ignore_ascii_case(one))
        || declares(path, &["openapi", "swagger", "asyncapi"])
}

/// A YAML or JSON file declaring one of these keys at the top level.
fn declares(path: &Path, words: &[&str]) -> bool {
    let extension = path.extension().and_then(|end| end.to_str());
    let extension = extension.unwrap_or_default().to_ascii_lowercase();
    if !matches!(extension.as_str(), "yaml" | "yml" | "json") {
        return false;
    }
    let mut head = vec![];
    let read = fs::File::open(path).and_then(|file| file.take(HEAD).read_to_end(&mut head));
    if read.is_err() {
        return false;
    }
    let head = String::from_utf8_lossy(&head);
    let names = |line: &str| {
        let line = line.trim_start_matches(['{', ' ', '\t', '"', '\u{feff}']);
        words.iter().any(|word| {
            line.strip_prefix(word)
                .is_some_and(|rest| rest.trim_start_matches('"').trim_start().starts_with(':'))
        })
    };
    head.lines()
        .any(|line| !line.starts_with([' ', '\t']) && names(line))
        || (extension == "json" && head.split(['{', ',']).any(names))
}

pub fn status(args: &StatusArgs, chosen: Option<&str>, out: &Out) -> Result<u8> {
    let here = env::current_dir().context("cannot determine the current folder")?;
    let dir = args.dir.as_deref().map_or(here, Path::to_owned);
    if !dir.is_dir() {
        return Err(Fail::usage(format!("{} is not a folder", dir.display())).into());
    }
    let dir = real(&dir);
    let opened = match chosen {
        Some(chosen) => Some(space::open(Some(chosen), None)?),
        None => match space::root_from(&dir) {
            Some(root) => {
                let files = Workspace::open(&root).with_context(|| root.display().to_string())?;
                Some(Space::of(files))
            }
            None => None,
        },
    };
    let shown = match &opened {
        Some(space) => Some(json!({
            "name": space.files.manifest().name,
            "path": real(space.files.root()).display().to_string(),
            "listed": workspace::is_listed(space)?,
            "counts": workspace::counts(&space.files),
        })),
        None => None,
    };
    let repo = Git::repo_of(&dir);
    let root = repo.clone().unwrap_or_else(|| dir.clone());
    let notes: Vec<String> = note::candidates(&root)
        .into_iter()
        .filter(|file| note::has(file))
        .map(|file| file.display().to_string())
        .collect();
    let has_app = vault::open()?.is_some();
    let version = env!("CARGO_PKG_VERSION");
    let json = json!({
        "version": version,
        "initialized": opened.is_some(),
        "workspace": shown,
        "git": repo.is_some(),
        "appData": has_app,
        "agentNotes": notes,
    });
    out.emit(&json, || {
        let mut lines = vec![format!("apivo {version}")];
        match &shown {
            Some(Value::Object(one)) => {
                let text = |key: &str| one[key].as_str().unwrap_or_default().to_owned();
                lines.push(format!(
                    "Workspace \"{}\" at {}",
                    text("name"),
                    text("path")
                ));
                let counts = &one["counts"];
                lines.push(format!(
                    "  {}, {}, {}",
                    plural(&counts["collections"], "collection"),
                    plural(&counts["requests"], "request"),
                    plural(&counts["environments"], "environment")
                ));
                let listed = match one["listed"].as_bool() {
                    Some(true) => "  Listed in the app",
                    _ => "  Not in the app's list yet; add it with apivo workspace add",
                };
                lines.push(listed.to_owned());
            }
            _ => lines.push("No workspace here; create one with apivo init".to_owned()),
        }
        lines.push(match notes.as_slice() {
            [] => "No instructions for coding agents yet; write them with apivo init --agent-note"
                .to_owned(),
            files => format!("Instructions for coding agents: {}", files.join(", ")),
        });
        lines.join("\n")
    })?;
    Ok(0)
}
