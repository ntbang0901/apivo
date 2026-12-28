//! `s1post mock generate`: generates a JavaScript mock, or regenerates one in place.

use std::{
    env, fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, anyhow, bail};
use s1post_mock::{
    DATASET_GONE, Fetched, Freshness, Made, add_code_mock, apply_made, dataset_of, dataset_tables,
    freshness, from_source, is_link, running, source_path, stored_path,
};
use s1post_model::Collection;
use s1post_store::{
    Doc, MockAnswers, MockDoc, MockFrom, MockMode, MockSourceKind, Workspace, dataset_file,
};
use serde_json::{Value, json};

use super::{
    find,
    loose::copy_folder,
    manage::{Declined, report},
    say,
};
use crate::{
    args::{GenerateArgs, GenerateMode, NetworkArgs},
    dataset::Shelf,
    load::Loader,
    network, workspace,
};

/// The workspace to read sources from and write the mock to. Outside any workspace it is a temporary one.
struct Desk {
    space: Workspace,
    /// Temporary folder, removed when done.
    scratch: Option<PathBuf>,
}

impl Drop for Desk {
    fn drop(&mut self) {
        if let Some(scratch) = &self.scratch {
            let _ = fs::remove_dir_all(scratch);
        }
    }
}

fn scratch() -> Result<Desk> {
    let root = env::temp_dir().join(format!("s1post-mock-{}", running::new_token()));
    let space = Workspace::create(&root, "Sinh mock")?;
    Ok(Desk {
        space,
        scratch: Some(root),
    })
}

fn desk() -> Result<Desk> {
    let here = env::current_dir()?;
    match workspace::root_of(&here) {
        Some(root) => Ok(Desk {
            space: Workspace::open(root).with_context(|| root.display().to_string())?,
            scratch: None,
        }),
        None => scratch(),
    }
}

async fn loader() -> Result<Loader> {
    Ok(Loader::new(network::client(&NetworkArgs::default())?, true))
}

fn extension(path: &Path) -> String {
    let end = path.extension().unwrap_or_default();
    end.to_string_lossy().to_ascii_lowercase()
}

/// A `.json` file is a Postman collection, an API description or a data table.
fn json_kind(path: &Path) -> Result<MockSourceKind> {
    let text = fs::read(path).with_context(|| path.display().to_string())?;
    let value: Value = serde_json::from_slice(&text).with_context(|| path.display().to_string())?;
    if value.get("openapi").is_some() || value.get("swagger").is_some() {
        return Ok(MockSourceKind::Spec);
    }
    if value.get("info").is_some() && Collection::parse(&text).is_ok() {
        return Ok(MockSourceKind::Collection);
    }
    Ok(MockSourceKind::Rows)
}

/// The request, folder or description file `path` points at, when it is a collection of the workspace.
fn collection_at(space: &Workspace, path: &Path) -> Option<String> {
    let path = path.canonicalize().ok()?;
    let found = space.collections().iter().find(|id| {
        space.get(id).is_ok_and(|entry| {
            let own = entry.path.canonicalize().ok();
            own.as_deref() == Some(&path) || own.as_deref().and_then(Path::parent) == Some(&path)
        })
    });
    found.cloned()
}

fn collection_named(space: &Workspace, wanted: &str) -> Option<String> {
    let all = space.collections();
    let by_id = all.iter().find(|id| *id == wanted);
    let by_name = || {
        let name = |id: &&String| space.get(id).is_ok_and(|one| one.doc.name() == wanted);
        let mut named = all.iter().filter(name);
        named.next().filter(|_| named.next().is_none())
    };
    by_id.or_else(by_name).cloned()
}

/// A `.yaml` file describing a dataset, not an API description.
fn is_dataset(path: &Path) -> bool {
    if !matches!(extension(path).as_str(), "yaml" | "yml") {
        return false;
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    name.ends_with(".dataset.yaml")
        || dataset_file(path).is_ok_and(|doc| {
            let is_spec = ["openapi", "swagger"]
                .iter()
                .any(|key| doc.extra.contains_key(*key));
            !is_spec && !doc.sources.is_empty()
        })
}

/// For a workspace dataset record the ID, so it is still found after a rename or move.
fn dataset_ref(space: &Workspace, path: &Path) -> String {
    let real = path.canonicalize().ok();
    let listed = space.datasets().iter().find(|id| {
        space
            .get(id)
            .is_ok_and(|entry| entry.path.canonicalize().ok() == real)
    });
    listed
        .cloned()
        .unwrap_or_else(|| stored_path(space.root(), path))
}

/// Source kind and the text recorded in `from.ref`.
fn detect(space: &Workspace, sources: &[String]) -> Result<(MockSourceKind, String)> {
    let here = env::current_dir()?;
    let file = |text: &str| {
        let path = source_path(&here, text);
        path.is_file().then_some(path)
    };
    let stored = |path: &Path| stored_path(space.root(), path);
    let [one] = sources else {
        if sources.is_empty() {
            return Ok((MockSourceKind::Sample, String::new()));
        }
        let tables = sources.iter().map(|text| {
            let path = file(text).with_context(|| format!("{text}: file not found"))?;
            if !matches!(extension(&path).as_str(), "csv" | "json") {
                bail!("{text}: with several sources only CSV or JSON files are accepted");
            }
            Ok(stored(&path))
        });
        let tables: Vec<String> = tables.collect::<Result<_>>()?;
        return Ok((MockSourceKind::Rows, tables.join("\n")));
    };
    if is_link(one) {
        return Ok((MockSourceKind::Spec, one.clone()));
    }
    if let Some(path) = file(one)
        && is_dataset(&path)
    {
        return Ok((MockSourceKind::Dataset, dataset_ref(space, &path)));
    }
    if let Some(id) = collection_at(space, &source_path(&here, one)) {
        return Ok((MockSourceKind::Collection, id));
    }
    if let Some(path) = file(one) {
        let kind = match extension(&path).as_str() {
            "csv" => MockSourceKind::Rows,
            "json" => json_kind(&path)?,
            _ => MockSourceKind::Spec,
        };
        return Ok((kind, stored(&path)));
    }
    if let Some(id) = collection_named(space, one) {
        return Ok((MockSourceKind::Collection, id));
    }
    let pick = dataset_of(space, one, &|_| true)
        .map_err(refused)?
        .with_context(|| format!("{one}: no file, collection or dataset has this name"))?;
    let datasets = space.datasets();
    // A typed ID is kept as is, because two datasets may share a name.
    let named = |id: &&String| {
        space
            .get(id)
            .is_ok_and(|entry| entry.doc.name() == pick.name)
    };
    let listed = datasets
        .iter()
        .find(|id| *id == one)
        .or_else(|| datasets.iter().find(named));
    Ok((
        MockSourceKind::Dataset,
        listed.cloned().unwrap_or_else(|| one.clone()),
    ))
}

/// `typed` is a source just typed on the command line: whoever types it answers for the file. A source
/// recorded in the mock is not, because a mock may come from someone else's repo.
async fn made(space: &Workspace, from: &MockFrom, typed: bool, outside: bool) -> Result<Made> {
    let may_read = move |_: &Path| typed || outside;
    let fetched = match from.kind {
        MockSourceKind::Spec if is_link(&from.source) => {
            Fetched::Document(loader().await?.bytes(&from.source).await?)
        }
        MockSourceKind::Dataset => {
            let pick = dataset_of(space, &from.source, &may_read)
                .map_err(refused)?
                .with_context(|| DATASET_GONE)?;
            let shelf = Shelf::new();
            // Dataset sources follow the same rule as `s1post run`.
            let tables = dataset_tables(&pick, &shelf.cache(), &|_| outside).map_err(refused)?;
            Fetched::Tables {
                name: pick.name,
                tables,
            }
        }
        _ => Fetched::Nothing,
    };
    from_source(space, from, &fetched, &may_read).map_err(refused)
}

fn refused(message: String) -> anyhow::Error {
    if message.contains("outside the workspace") {
        return anyhow!("{message}. Add --allow-outside-files if the file is yours");
    }
    anyhow!(message)
}

/// A generated mock, for reporting back.
struct Written {
    id: String,
    home: PathBuf,
    doc: MockDoc,
    updated: bool,
}

fn home_of(space: &Workspace, id: &str) -> Result<(PathBuf, MockDoc)> {
    let entry = space.get(id)?;
    let home = entry.path.parent().context("the mock has no folder")?;
    match entry.doc.as_ref() {
        Doc::Mock(doc) if entry.problem.is_none() => Ok((home.to_owned(), (**doc).clone())),
        _ => bail!("the mock file is broken, so it cannot be edited yet"),
    }
}

fn save(space: &mut Workspace, id: &str, doc: MockDoc) -> Result<()> {
    space.save(id, Doc::Mock(Box::new(doc)), None)?;
    Ok(())
}

async fn update(
    space: &mut Workspace,
    wanted: &str,
    force: bool,
    outside: bool,
) -> Result<Written> {
    let id = find(space, wanted)?;
    let (_, mut doc) = home_of(space, &id)?;
    let name = doc.name.clone();
    let Some(from) = doc
        .from
        .clone()
        .filter(|_| doc.answers == MockAnswers::Code)
    else {
        bail!("mock \"{name}\" was not generated from a source, so there is nothing to regenerate");
    };
    let made = made(space, &from, false, outside).await?;
    let updated = match freshness(&doc, &made) {
        _ if force => true,
        Freshness::Current => false,
        Freshness::Untouched => true,
        Freshness::Edited => {
            let message = format!(
                "the code of mock \"{name}\" was edited by hand. Add --force to overwrite the edits"
            );
            return Err(Declined(message).into());
        }
    };
    if updated {
        apply_made(&mut doc, &made);
        save(space, &id, doc)?;
    }
    let (home, doc) = home_of(space, &id)?;
    Ok(Written {
        id,
        home,
        doc,
        updated,
    })
}

fn same_name(space: &Workspace, name: &str) -> Option<String> {
    let mocks = space.mocks().iter();
    let mut named = mocks.filter(|id| space.get(id).is_ok_and(|one| one.doc.name() == name));
    named.next().cloned()
}

/// Writes the mock into the workspace's `mocks/`.
fn put_here(
    space: &mut Workspace,
    made: &Made,
    from: MockFrom,
    args: &GenerateArgs,
) -> Result<Written> {
    let existing = same_name(space, &made.name);
    let id = match existing {
        Some(id) if args.force => {
            let (_, mut doc) = home_of(space, &id)?;
            doc.answers = MockAnswers::Code;
            doc.collection = Some(from.source.clone()).filter(|source| space.get(source).is_ok());
            doc.from = Some(from);
            apply_made(&mut doc, made);
            // Every scenario of an old mock that replies with examples needs code.
            for scenario in &mut doc.scenarios {
                scenario.code.get_or_insert_with(|| made.main.clone());
            }
            save(space, &id, doc)?;
            id
        }
        Some(_) => {
            let name = &made.name;
            let message = format!(
                "a mock named \"{name}\" already exists. Regenerate it with --update \"{name}\", or add --force"
            );
            return Err(Declined(message).into());
        }
        None => add_code_mock(space, made, Some(from), None)?,
    };
    if let Some(port) = args.port {
        let (_, mut doc) = home_of(space, &id)?;
        doc.port = port;
        save(space, &id, doc)?;
    }
    let (home, doc) = home_of(space, &id)?;
    Ok(Written {
        id,
        home,
        doc,
        updated: false,
    })
}

/// Writes the mock's folder into `output`.
fn put_out(made: &Made, from: MockFrom, output: &Path, args: &GenerateArgs) -> Result<Written> {
    let mut desk = scratch()?;
    let id = add_code_mock(&mut desk.space, made, Some(from), None)?;
    if let Some(port) = args.port {
        let (_, mut doc) = home_of(&desk.space, &id)?;
        doc.port = port;
        save(&mut desk.space, &id, doc)?;
    }
    let (built, doc) = home_of(&desk.space, &id)?;
    let folder = built.file_name().context("the mock has no folder")?;
    let home = output.join(folder);
    if home.exists() {
        if !args.force {
            let message = format!(
                "{} already exists. Add --force to overwrite it",
                home.display()
            );
            return Err(Declined(message).into());
        }
        if !home.join("mock.yaml").is_file() {
            bail!(
                "{} is not a mock folder, so it is not overwritten. Rename the mock with --name, or write elsewhere",
                home.display()
            );
        }
    }
    copy_folder(&built, &home).with_context(|| home.display().to_string())?;
    Ok(Written {
        id,
        home,
        doc,
        updated: false,
    })
}

async fn work(args: &GenerateArgs) -> Result<()> {
    let mut desk = desk()?;
    let written = if let Some(wanted) = &args.update {
        if desk.scratch.is_some() {
            bail!("--update must run inside the workspace of that mock");
        }
        update(
            &mut desk.space,
            wanted,
            args.force,
            args.allow_outside_files,
        )
        .await?
    } else {
        if args.output.is_none() && desk.scratch.is_some() {
            bail!("run inside an s1post workspace, or write to another folder with --output");
        }
        let (kind, mut source) = detect(&desk.space, &args.sources)?;
        // For a mock outside the workspace relative paths mean nothing.
        let has_files = [
            MockSourceKind::Rows,
            MockSourceKind::Spec,
            MockSourceKind::Dataset,
        ];
        if args.output.is_some() && has_files.contains(&kind) {
            let lines = source.lines().map(|line| {
                if is_link(line) || !source_path(desk.space.root(), line).is_file() {
                    line.to_owned()
                } else {
                    let path = source_path(desk.space.root(), line);
                    path.canonicalize()
                        .unwrap_or(path)
                        .to_string_lossy()
                        .into_owned()
                }
            });
            source = lines.collect::<Vec<_>>().join("\n");
        }
        let mode = match (kind, args.mode) {
            (MockSourceKind::Rows | MockSourceKind::Sample | MockSourceKind::Dataset, _) => {
                MockMode::Stateful
            }
            (_, Some(GenerateMode::Stateful)) => MockMode::Stateful,
            _ => MockMode::Static,
        };
        let from = MockFrom {
            kind,
            source,
            mode,
            sync: args.sync && kind != MockSourceKind::Sample,
            ..MockFrom::default()
        };
        let mut made = made(&desk.space, &from, true, args.allow_outside_files).await?;
        if let Some(name) = &args.name {
            name.clone_into(&mut made.name);
        }
        match &args.output {
            None => put_here(&mut desk.space, &made, from, args)?,
            Some(output) => put_out(&made, from, output, args)?,
        }
    };
    let Written {
        id,
        home,
        doc,
        updated,
    } = written;
    let name = &doc.name;
    if args.json {
        let from = doc.from.as_ref();
        say(&json!({
            "id": id,
            "name": name,
            "path": home,
            "port": doc.port,
            "mode": from.map(|from| from.mode),
            "source": from.map(|from| &from.source),
            "updated": updated,
        })
        .to_string());
        return Ok(());
    }
    let shown = home.display();
    match (&args.update, updated) {
        (Some(_), true) => say(&format!("Regenerated mock \"{name}\" at {shown}")),
        (Some(_), false) => say(&format!(
            "The sources of mock \"{name}\" have not changed, so the code is kept"
        )),
        (None, _) => {
            say(&format!("Generated mock \"{name}\" at {shown}"));
            let target = match &args.output {
                Some(_) => format!("\"{shown}\""),
                None => format!("\"{name}\""),
            };
            say(&format!("Run it with: s1post mock run {target}"));
        }
    }
    Ok(())
}

pub async fn generate(args: GenerateArgs) -> Result<u8> {
    report(args.json, work(&args).await)
}
