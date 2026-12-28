//! `s1post dataset`: the entry to the subcommands, how results print and how errors are reported.

use std::{
    fs,
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

use anyhow::{Context, Result};
use s1post_core::plural;
use s1post_dataset::{Files, Loaded, Trouble, TroubleKind};
use s1post_store::{
    DatasetDoc, Doc, Place, SourceDoc, Workspace, dataset_file, new_id, write_dataset_file,
};
use serde_json::{Map, Value, json};

use super::{Found, Shelf, find, find_even_broken, located, source, view, workspace_near};
use crate::manage::space::root_from;
use crate::{
    args::{
        CreateDatasetArgs, DatasetCommand, DeleteDatasetArgs, GetDatasetArgs, ListDatasetsArgs,
    },
    ask,
    output::print,
    problem,
    text::{clean, table},
};

/// Returns the exit code: 1 on failure; usage mistakes are already refused with code 2.
pub async fn command(command: DatasetCommand, json: bool) -> u8 {
    let out = Out { json };
    match run(command, &out).await {
        Ok(()) => 0,
        Err(error) => {
            out.failed(&error);
            1
        }
    }
}

async fn run(command: DatasetCommand, out: &Out) -> Result<()> {
    let shelf = Shelf::new();
    match command {
        DatasetCommand::Create(args) => create(args, out),
        DatasetCommand::List(args) => list(&args, out),
        DatasetCommand::Get(args) => get(&args, &shelf, out),
        DatasetCommand::Delete(args) => delete(&args, out),
        DatasetCommand::Source { command } => source::command(command, &shelf, out),
        DatasetCommand::View { command } => view::command(command, &shelf, out).await,
        DatasetCommand::Query(args) => {
            let found = find(&args.dataset, None)?;
            view::answer(&found, &args.query, &args.values, &shelf, out).await
        }
    }
}

pub(super) struct Out {
    pub json: bool,
}

impl Out {
    /// `data` is the object for `--json`, `text` what people read.
    pub fn done(&self, data: Value, text: impl FnOnce() -> String) -> Result<()> {
        if !self.json {
            return print(clean(&text()).as_bytes());
        }
        let mut all = Map::from_iter([("ok".to_owned(), Value::Bool(true))]);
        if let Value::Object(data) = data {
            all.extend(data);
        }
        print(format!("{}\n", Value::Object(all)).as_bytes())
    }

    fn failed(&self, error: &anyhow::Error) {
        let message = problem::explain(error);
        if !self.json {
            let _ = writeln!(io::stderr(), "Error: {}", clean(&message));
            return;
        }
        let trouble = error.downcast_ref::<Trouble>();
        let kind = trouble.map_or(TroubleKind::Other, |trouble| trouble.kind);
        let said = json!({"ok": false, "error": {
            "code": kind,
            "message": message,
            "at": trouble.and_then(|trouble| trouble.at),
        }});
        let _ = print(format!("{said}\n").as_bytes());
    }
}

/// Loads the file of one source. The user names the file, so files outside the workspace are read too.
pub(super) fn load(shelf: &Shelf, root: &Path, source: &SourceDoc) -> Result<Loaded, Trouble> {
    let file = Files {
        root,
        outside: &|_| true,
    }
    .open(&source.path)?;
    let stop = AtomicBool::new(false);
    shelf
        .cache()
        .load(&file, &source.read, &stop, &mut |_, _| {})
}

fn create(args: CreateDatasetArgs, out: &Out) -> Result<()> {
    let name = args.name.trim().to_owned();
    if name.is_empty() {
        return Err(Trouble::other("--name is empty").into());
    }
    let doc = DatasetDoc {
        name: name.clone(),
        description: args.description.unwrap_or_default(),
        ..DatasetDoc::default()
    };
    let (id, path) = match args.file {
        Some(file) => (write_new(&file, &doc, args.force)?, file),
        None => add_to_workspace(doc, args.force)?,
    };
    let file = path.display().to_string();
    out.done(json!({"id": id, "name": name, "file": file}), || {
        format!(
            "Created dataset {name}: {file}\nAdd data with: s1post dataset source add {} --file FILE\n",
            quoted(&file)
        )
    })
}

fn write_new(file: &Path, doc: &DatasetDoc, force: bool) -> Result<String> {
    let yaml = file
        .extension()
        .is_some_and(|end| end == "yaml" || end == "yml");
    if !yaml {
        return Err(Trouble::other("a dataset file must end in .yaml").into());
    }
    if file.exists() {
        if !force {
            let said = format!(
                "file {} already exists; add --force to overwrite",
                file.display()
            );
            return Err(Trouble::refused(said).into());
        }
        if dataset_file(file).is_err() {
            let said = format!(
                "{} is not a dataset file, so it is not overwritten",
                file.display()
            );
            return Err(Trouble::refused(said).into());
        }
    }
    if let Some(folder) = file
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
    {
        fs::create_dir_all(folder)
            .with_context(|| format!("cannot create {}", folder.display()))?;
    }
    let id = new_id();
    write_dataset_file(file, &id, doc)?;
    Ok(id)
}

fn add_to_workspace(doc: DatasetDoc, force: bool) -> Result<(String, PathBuf)> {
    let Some(root) = workspace_near(None) else {
        let said =
            "no workspace found here; give a file path: s1post dataset create try.yaml --name NAME";
        return Err(Trouble::missing(said).into());
    };
    let mut space = Workspace::open(&root)?;
    let lower = doc.name.to_lowercase();
    let taken = space.datasets().iter().any(|id| {
        space
            .get(id)
            .is_ok_and(|entry| entry.doc.name().to_lowercase() == lower)
    });
    if taken && !force {
        let said = format!(
            "a dataset named {} already exists; add --force to create it anyway",
            doc.name
        );
        return Err(Trouble::refused(said).into());
    }
    let id = space.add(Doc::Dataset(Box::new(doc)), &Place::default())?;
    let path = space.get(&id)?.path.clone();
    Ok((id, path))
}

fn list(args: &ListDatasetsArgs, out: &Out) -> Result<()> {
    let start = match &args.folder {
        Some(folder) => folder.clone(),
        None => PathBuf::from("."),
    };
    let start = start
        .canonicalize()
        .map_err(|_| Trouble::missing(format!("folder {} not found", start.display())))?;
    let Some(root) = root_from(&start) else {
        let said = format!("{} is not inside a workspace", start.display());
        return Err(Trouble::missing(said).into());
    };
    let root = root.as_path();
    let space = Workspace::open(root)?;
    let mut all = vec![];
    for entry in space.datasets().iter().filter_map(|id| space.get(id).ok()) {
        let Doc::Dataset(doc) = entry.doc.as_ref() else {
            continue;
        };
        let file = entry.path.strip_prefix(root).unwrap_or(&entry.path);
        all.push(json!({
            "id": entry.id,
            "name": doc.name,
            "file": file.display().to_string(),
            "sources": doc.sources.len(),
            "views": doc.views.len(),
            "error": entry.problem.as_ref().map(located),
        }));
    }
    let data = json!({"datasets": all});
    out.done(data, || {
        if all.is_empty() {
            return "The workspace has no datasets yet.\n".to_owned();
        }
        let mut rows = vec![
            ["NAME", "SOURCES", "VIEWS", "FILE", "ID"]
                .map(str::to_owned)
                .to_vec(),
        ];
        rows.extend(all.iter().map(|one| {
            let file = plain(&one["file"]);
            let file = match one["error"].as_str() {
                Some(problem) => format!("{file} (broken: {problem})"),
                None => file,
            };
            vec![
                plain(&one["name"]),
                plain(&one["sources"]),
                plain(&one["views"]),
                file,
                plain(&one["id"]),
            ]
        }));
        table(&rows)
    })
}

fn get(args: &GetDatasetArgs, shelf: &Shelf, out: &Out) -> Result<()> {
    let found = find(&args.dataset, None)?;
    let sources: Vec<Value> = found
        .doc
        .sources
        .iter()
        .map(|source| about(shelf, &found, source, args.no_load))
        .collect();
    let views: Vec<Value> = found
        .doc
        .views
        .iter()
        .map(|view| json!({"id": view.id, "name": view.name, "query": view.query}))
        .collect();
    let file = found.path.display().to_string();
    let data = json!({
        "id": found.id,
        "name": found.doc.name,
        "description": found.doc.description,
        "file": file,
        "sources": sources,
        "views": views,
    });
    out.done(data, || {
        let mut said = format!("{}  ({file})\n", found.doc.name);
        if !found.doc.description.is_empty() {
            said += &format!("{}\n", found.doc.description);
        }
        for source in &sources {
            said += &format!(
                "\nSource {}: {}\n",
                plain(&source["name"]),
                plain(&source["path"])
            );
            if let Some(problem) = source["error"].as_str() {
                said += &format!("  error: {problem}\n");
                continue;
            }
            let Some(columns) = source["columns"].as_array() else {
                said += "  not loaded\n";
                continue;
            };
            said += &format!("  {}\n", plural(plain(&source["rows"]), "row"));
            for column in columns {
                said += &format!(
                    "  - {} ({})\n",
                    plain(&column["name"]),
                    plain(&column["kind"])
                );
            }
        }
        for view in &views {
            said += &format!("\nView {}:\n", plain(&view["name"]));
            for line in plain(&view["query"]).lines() {
                said += &format!("  {line}\n");
            }
        }
        said
    })
}

fn about(shelf: &Shelf, found: &Found, source: &SourceDoc, no_load: bool) -> Value {
    let loaded = if no_load {
        let files = Files {
            root: &found.root,
            outside: &|_| true,
        };
        files
            .open(&source.path)
            .map(|file| shelf.cache().cached(&file, &source.read))
    } else {
        load(shelf, &found.root, source).map(Some)
    };
    let mut said = json!({"id": source.id, "name": source.name, "path": source.path});
    match loaded {
        Ok(Some(loaded)) => {
            said["columns"] = json!(loaded.columns);
            said["rows"] = loaded.rows.into();
            said["ragged"] = loaded.ragged.into();
        }
        Ok(None) => {}
        Err(trouble) => said["error"] = trouble.message.into(),
    }
    said
}

fn delete(args: &DeleteDatasetArgs, out: &Out) -> Result<()> {
    let found = find_even_broken(&args.dataset, None)?;
    let name = &found.doc.name;
    let file = found.path.display().to_string();
    if !args.yes
        && !confirmed(&format!(
            "Permanently delete dataset {name} ({file})? Data files are kept. [y/N]: "
        ))?
    {
        return Err(Trouble::stopped().into());
    }
    fs::remove_file(&found.path).with_context(|| format!("cannot delete {file}"))?;
    out.done(json!({"id": found.id, "name": name, "file": file}), || {
        format!("Deleted dataset {name}. The data files are kept.\n")
    })
}

fn confirmed(question: &str) -> Result<bool> {
    if !io::stdin().is_terminal() {
        let said = "cannot ask for confirmation without a terminal; add -y to delete";
        return Err(Trouble::refused(said).into());
    }
    let mut err = io::stderr();
    let _ = write!(err, "{}", clean(question));
    let _ = err.flush();
    let mut answer = String::new();
    io::stdin()
        .read_line(&mut answer)
        .context("cannot read the answer")?;
    Ok(ask::agreed(&answer))
}

/// A JSON value as people read it: strings without quotes.
pub(super) fn plain(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_owned)
}

/// A path with spaces needs quotes when pasted back into a terminal.
fn quoted(path: &str) -> String {
    if path.contains(char::is_whitespace) {
        format!("\"{path}\"")
    } else {
        path.to_owned()
    }
}
