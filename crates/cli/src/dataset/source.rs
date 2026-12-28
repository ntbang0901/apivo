//! `s1post dataset source`: the files that make up a dataset's tables.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use s1post_core::plural;
use s1post_dataset::{Trouble, keep_copy, rename_source, sql};
use s1post_store::{CsvOptions, JsonOptions, ReadOptions, SourceDoc, new_id};
use serde_json::{Value, json};

use super::{
    Found, Shelf,
    command::{Out, load, plain},
    find, save,
};
use crate::{
    args::{AddSourceArgs, ReadArgs, SourceArgs, SourceCommand, UpdateSourceArgs},
    text::table,
};

pub(super) fn command(command: SourceCommand, shelf: &Shelf, out: &Out) -> Result<()> {
    match command {
        SourceCommand::Add(args) => add(args, shelf, out),
        SourceCommand::List(args) => list(&find(&args.dataset, None)?, out),
        SourceCommand::Update(args) => update(args, shelf, out),
        SourceCommand::Remove(args) => remove(&args, out),
    }
}

fn add(args: AddSourceArgs, shelf: &Shelf, out: &Out) -> Result<()> {
    let mut found = find(&args.dataset, None)?;
    let from = existing(&args.file)?;
    let name = match &args.name {
        Some(name) => name.trim().to_owned(),
        None => free_name(&found, &from),
    };
    let mut source = SourceDoc {
        id: new_id(),
        name,
        path: from.display().to_string(),
        read: read_options(&args.read, false, ReadOptions::default())?,
        ..SourceDoc::default()
    };
    // Duplicate names and unreadable files must be refused before copying, so no stray copy is left.
    let mut named = found.doc.clone();
    named.sources.push(source.clone());
    if let Some(problem) = named.name_clash() {
        return Err(Trouble::refused(problem).into());
    }
    let loaded = load(shelf, &found.root, &source)?;
    source.path = kept(&found.root, &from, args.ref_only)?;
    found.doc.sources.push(source.clone());
    save(&found)?;
    let data = json!({
        "id": source.id,
        "name": source.name,
        "path": source.path,
        "rows": loaded.rows,
        "columns": loaded.columns,
    });
    out.done(data, || {
        format!(
            "Added source {} ({}, {}): {}\n",
            source.name,
            plural(loaded.rows, "row"),
            plural(loaded.columns.len(), "column"),
            source.path
        )
    })
}

fn list(found: &Found, out: &Out) -> Result<()> {
    let sources: Vec<Value> = found
        .doc
        .sources
        .iter()
        .map(|source| {
            let mut said = json!(source.read);
            said["id"] = source.id.as_str().into();
            said["name"] = source.name.as_str().into();
            said["path"] = source.path.as_str().into();
            said
        })
        .collect();
    out.done(json!({"sources": sources}), || {
        if sources.is_empty() {
            return "The dataset has no sources yet.\n".to_owned();
        }
        let mut rows = vec![vec!["TABLE".to_owned(), "FILE".to_owned(), "ID".to_owned()]];
        rows.extend(
            sources
                .iter()
                .map(|one| vec![plain(&one["name"]), plain(&one["path"]), plain(&one["id"])]),
        );
        table(&rows)
    })
}

fn update(args: UpdateSourceArgs, shelf: &Shelf, out: &Out) -> Result<()> {
    let mut found = find(&args.which.dataset, None)?;
    let id = source_of(&found, &args.which.source)?.id.clone();
    if let Some(name) = &args.name {
        rename_source(&mut found.doc, &id, name.trim()).map_err(Trouble::refused)?;
    }
    let root = found.root.clone();
    let source = found
        .doc
        .sources
        .iter_mut()
        .find(|source| source.id == id)
        .context("the dataset no longer has this source")?;
    let changed = args.file.is_some() || args.header || has_options(&args.read);
    source.read = read_options(&args.read, args.header, source.read.clone())?;
    if let Some(file) = &args.file {
        let from = existing(file)?;
        source.path = from.display().to_string();
        load(shelf, &root, source)?;
        source.path = kept(&root, &from, args.ref_only)?;
    } else if changed {
        load(shelf, &root, source)?;
    } else if args.name.is_none() {
        return Err(
            Trouble::other("nothing to change: give --name, --file or a read option").into(),
        );
    }
    let (name, path) = (source.name.clone(), source.path.clone());
    save(&found)?;
    out.done(json!({"id": id, "name": name, "path": path}), || {
        format!("Updated source {name}: {path}\n")
    })
}

fn remove(args: &SourceArgs, out: &Out) -> Result<()> {
    let mut found = find(&args.dataset, None)?;
    let source = source_of(&found, &args.source)?.clone();
    let using: Vec<String> = found
        .doc
        .views
        .iter()
        .filter(|view| !sql::mentioned(&view.query, [source.name.as_str()].into_iter()).is_empty())
        .map(|view| view.name.clone())
        .collect();
    found.doc.sources.retain(|one| one.id != source.id);
    save(&found)?;
    let data = json!({
        "id": source.id,
        "name": source.name,
        "path": source.path,
        "viewsUsing": using,
    });
    out.done(data, || {
        let mut said = format!(
            "Removed source {}. File {} is kept.\n",
            source.name, source.path
        );
        if !using.is_empty() {
            said += &format!(
                "Views that still read this source will fail: {}\n",
                using.join(", ")
            );
        }
        said
    })
}

fn source_of<'a>(found: &'a Found, wanted: &str) -> Result<&'a SourceDoc, Trouble> {
    let source = found.doc.source(wanted);
    source.ok_or_else(|| Trouble::missing(format!("no source is named {wanted}")))
}

fn existing(file: &Path) -> Result<PathBuf, Trouble> {
    file.canonicalize()
        .map_err(|_| Trouble::missing(format!("file {} not found", file.display())))
}

/// The path to write into the dataset. `from` is the real path of the user's file.
fn kept(root: &Path, from: &Path, ref_only: bool) -> Result<String> {
    let real = root
        .canonicalize()
        .with_context(|| format!("cannot open {}", root.display()))?;
    if let Ok(inside) = from.strip_prefix(&real) {
        let parts: Vec<_> = inside
            .iter()
            .map(|part| part.to_string_lossy().into_owned())
            .collect();
        return Ok(parts.join("/"));
    }
    if ref_only {
        return Ok(from.display().to_string());
    }
    let name = from.file_name().unwrap_or_default().to_string_lossy();
    keep_copy(root, from, &name).with_context(|| format!("cannot copy {}", from.display()))
}

/// A table name from the file name, usable in SQL without quotes and not yet taken.
fn free_name(found: &Found, file: &Path) -> String {
    let stem = file.file_stem().unwrap_or_default().to_string_lossy();
    let parts: Vec<&str> = stem
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|part| !part.is_empty())
        .collect();
    let mut base = parts.join("_").trim_matches('_').to_owned();
    if !base.starts_with(|c: char| c.is_alphabetic() || c == '_') {
        base = format!("data_{base}").trim_end_matches('_').to_owned();
    }
    (1..)
        .map(|number| match number {
            1 => base.clone(),
            _ => format!("{base}_{number}"),
        })
        .find(|name| {
            let lower = name.to_lowercase();
            let sources = found.doc.sources.iter().map(|one| &one.name);
            let mut taken = sources.chain(found.doc.views.iter().map(|one| &one.name));
            !taken.any(|one| one.to_lowercase() == lower)
        })
        .unwrap_or_default()
}

fn has_options(args: &ReadArgs) -> bool {
    args.delimiter.is_some()
        || args.encoding.is_some()
        || args.no_header
        || args.rows_path.is_some()
        || args.sheet.is_some()
}

/// The current read options, plus what the user just typed.
fn read_options(args: &ReadArgs, header: bool, mut read: ReadOptions) -> Result<ReadOptions> {
    if let Some(delimiter) = &args.delimiter {
        let delimiter = match delimiter.as_str() {
            "tab" | "\\t" => "\t",
            other if other.chars().count() == 1 => other,
            _ => return Err(Trouble::other("--delimiter is a single character, or tab").into()),
        };
        csv(&mut read).delimiter = Some(delimiter.to_owned());
    }
    if let Some(encoding) = &args.encoding {
        csv(&mut read).encoding = Some(encoding.clone());
    }
    if args.no_header {
        csv(&mut read).header = Some(false);
    }
    if header && let Some(csv) = &mut read.csv {
        csv.header = None;
    }
    if let Some(rows) = &args.rows_path {
        read.json = Some(JsonOptions {
            rows: Some(rows.clone()),
        });
    }
    if let Some(sheet) = &args.sheet {
        read.sheet = Some(sheet.clone());
    }
    Ok(read)
}

fn csv(read: &mut ReadOptions) -> &mut CsvOptions {
    read.csv.get_or_insert_default()
}
