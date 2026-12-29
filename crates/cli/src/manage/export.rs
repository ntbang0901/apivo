//! `apivo export` and `apivo convert`: files for other apps, never with secret values.

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::Arc,
};

use anyhow::Result;
use apivo_core::plural;
use apivo_exchange::{
    Chosen, current_id,
    write::{Environment, Export, OutFile, Writer, archive, file_stem, writers},
};
use apivo_runner::Redactor;
use apivo_shared::{
    export::{self, Allowed, Gathered, Picked, PlainPart, PlainSecret},
    import::plan::Plan,
    scan::{Judge, ScanMode},
    workspace::real,
};
use apivo_store::{CollectionDoc, Doc, GLOBALS, Kind, Tree, new_id};
use serde_json::{Map, Value, json};

use super::{
    find, guard, import,
    out::Out,
    space::{self, Space},
};
use crate::{
    args::{ConvertArgs, ExportArgs, OutputArgs},
    fail::{Code, Fail},
    output::{self, Access, print},
    vault,
    workspace::root_of,
};

/// The app's own format.
const OWN: &str = "apivo";

const EXPORTABLE: [Kind; 6] = [
    Kind::Collection,
    Kind::Folder,
    Kind::Request,
    Kind::WebSocket,
    Kind::Grpc,
    Kind::Environment,
];

pub fn run(args: &ExportArgs, space: &Space, out: &Out) -> Result<u8> {
    let writer = writer(&args.format)?;
    let ids = chosen(space, &args.places)?;
    let picked = Picked::read(&space.files, ids.as_deref())?;
    let mut known = Redactor::new();
    let store = match space.db()? {
        Some(db) => Some(space.values(db)?),
        None => None,
    };
    if let Some(store) = store {
        // An unreadable store only loses the warning; it does not block the export.
        let _ = export::learn_secrets(&space.files, store, &mut known);
    }
    let allowed = Allowed {
        secrets: false,
        local_values: args.local_values,
    };
    let mut gathered = export::gather(picked, store, allowed, known)?;
    // The user did not name the globals, so with no variables do not add an empty file.
    if ids.is_none() {
        gathered
            .export
            .globals
            .take_if(|globals| globals.variables.is_empty());
    }
    let watch = Watch {
        judge: space.judge()?,
        blocks: space.scan_mode()? == ScanMode::Block,
    };
    write(writer, &gathered, &watch, &args.out, out)
}

/// How hardcoded secrets in what is about to be written are judged.
struct Watch {
    judge: Judge,
    /// The workspace is blocking: nothing is exported while something is hardcoded.
    blocks: bool,
}

impl Watch {
    /// A workspace file follows that workspace's blocking level and ignore list.
    fn over(sources: &[String]) -> Result<Self> {
        let mut found: Option<Self> = None;
        let roots: BTreeSet<_> = sources
            .iter()
            .filter(|source| Path::new(source).exists())
            .filter_map(|source| root_of(&real(Path::new(source))).map(Path::to_owned))
            .collect();
        for root in roots {
            let space = space::open(Some(&root.to_string_lossy()), None)?;
            let blocks = space.scan_mode()? == ScanMode::Block;
            match &mut found {
                Some(found) => found.blocks |= blocks,
                None => {
                    found = Some(Self {
                        judge: space.judge()?,
                        blocks,
                    });
                }
            }
        }
        match found {
            Some(found) => Ok(found),
            None => Ok(Self {
                judge: Judge::new(vault::open()?.as_ref(), "", None, vec![])?,
                blocks: false,
            }),
        }
    }
}

pub async fn convert(args: &ConvertArgs, out: &Out) -> Result<u8> {
    let writer = writer(&args.to)?;
    let plan = import::read_loose(&args.sources, args.format.as_deref()).await?;
    let (picked, known) = bundled(&plan)?;
    let gathered = export::gather(picked, None, Allowed::default(), known)?;
    for note in plan
        .rows
        .iter()
        .filter_map(|row| row.outcome.as_ref().ok())
        .flat_map(|bundle| &bundle.notes)
    {
        out.note(&format!(
            "Note: {}{}",
            import::prefix(&note.place),
            note.text
        ));
    }
    write(
        writer,
        &gathered,
        &Watch::over(&args.sources)?,
        &args.out,
        out,
    )
}

fn writer(id: &str) -> Result<&'static dyn Writer> {
    let found = writers()
        .iter()
        .find(|writer| writer.id() == current_id(id));
    found.copied().ok_or_else(|| {
        let ids: Vec<_> = writers().iter().map(|writer| writer.id()).collect();
        Fail::usage(format!(
            "cannot write format \"{id}\". Available: {}",
            ids.join(", ")
        ))
        .into()
    })
}

/// `None` means the whole workspace.
fn chosen(space: &Space, places: &[String]) -> Result<Option<Vec<String>>> {
    let one = |key: &String| {
        if key == GLOBALS {
            return Ok(GLOBALS.to_owned());
        }
        let what = "collection, folder, request or environment";
        let entry = find::item(&space.files, key, &EXPORTABLE, what)?;
        Ok(entry.id.clone())
    };
    let ids: Vec<String> = places.iter().map(one).collect::<Result<_>>()?;
    Ok((!ids.is_empty()).then_some(ids))
}

/// Collects what was read from the sources into one export.
fn bundled(plan: &Plan) -> Result<(Picked, Redactor)> {
    let mut all = Export::default();
    let mut lone = vec![];
    let mut known = Redactor::new();
    let mut globals = vec![];
    for row in &plan.rows {
        let Ok(bundle) = &row.outcome else { continue };
        all.collections.extend(bundle.collections.iter().cloned());
        let requests = bundle.requests.iter().cloned();
        lone.extend(requests.map(|doc| Doc::Request(Box::new(doc))));
        lone.extend(bundle.others.iter().cloned());
        all.environments
            .extend(bundle.environments.iter().map(|doc| Environment {
                id: new_id(),
                doc: doc.clone(),
                chosen: true,
            }));
        globals.extend(bundle.globals.iter().cloned());
    }
    if !lone.is_empty() {
        let doc = CollectionDoc {
            name: import::GROUP.to_owned(),
            ..CollectionDoc::default()
        };
        let leaf = |doc| Tree {
            id: new_id(),
            doc: Arc::new(doc),
            children: vec![],
        };
        all.collections.push(Tree {
            id: new_id(),
            doc: Arc::new(Doc::Collection(doc)),
            children: lone.into_iter().map(leaf).collect(),
        });
    }
    if !globals.is_empty() {
        all.globals = Some(apivo_store::EnvironmentDoc {
            name: "Globals".to_owned(),
            variables: globals,
            ..Default::default()
        });
    }
    let title = match (all.collections.as_slice(), all.environments.as_slice()) {
        ([only], _) => only.doc.name().to_owned(),
        ([], [only]) => only.doc.name.clone(),
        ([], []) if all.globals.is_none() => return Err(import::nothing(plan).into()),
        _ => "workspace".to_owned(),
    };
    all.workspace.clone_from(&title);
    let secrets = all
        .environments
        .iter()
        .flat_map(|one| &one.doc.variables)
        .chain(all.globals.iter().flat_map(|doc| &doc.variables))
        .filter(|variable| variable.secret);
    for value in secrets.filter_map(|variable| variable.value.as_ref()) {
        known.hide(&apivo_core::value_to_text(value));
    }
    Ok((Picked::loose(all, title), known))
}

fn write(
    writer: &'static dyn Writer,
    gathered: &Gathered,
    watch: &Watch,
    target: &OutputArgs,
    out: &Out,
) -> Result<u8> {
    let options = options(writer, &target.option)?;
    let output = writer
        .write(&gathered.export, &Chosen::new(writer.options(), &options))
        .map_err(Fail::refused)?;
    if output.files.is_empty() {
        return Err(Fail::new(Code::Failed, "nothing to export").into());
    }
    let plain = export::plain_secrets(gathered, &watch.judge, writer)?;
    if let Some(problem) = &watch.judge.problem {
        out.note(problem);
    }
    let held: Vec<_> = plain.iter().filter(|one| one.is_scanned()).collect();
    if watch.blocks && !held.is_empty() {
        return Err(Fail::refused(format!(
            "this workspace blocks hardcoded secrets, so nothing was exported:\n{}\n{}",
            guard::lines(held.into_iter().map(spot)),
            guard::HOW
        ))
        .into());
    }
    let omissions: Vec<(String, String)> = gathered
        .left_out
        .iter()
        .chain(&output.omissions)
        .map(|one| {
            let name = gathered.path_of(gathered.original(&one.item));
            (name, one.note.text())
        })
        .collect();
    let written = place(writer, gathered, output.files, target)?;

    for (name, text) in &omissions {
        out.note(&format!("Note: {}{text}", import::prefix(name)));
    }
    if !plain.is_empty() {
        out.note("Hardcoded passwords or tokens will be in the file; check before sharing it:");
        for secret in &plain {
            out.note(&format!("  {}", spot(secret)));
        }
    }
    let left_out: Vec<Value> = gathered
        .secrets
        .iter()
        .map(|one| json!({"name": one.name, "variables": one.variables}))
        .collect();
    if !left_out.is_empty() {
        let count: usize = gathered.secrets.iter().map(|one| one.variables.len()).sum();
        out.note(&format!(
            "Values of {} were not written",
            plural(count, "secret variable")
        ));
    }
    let report = json!({
        "files": written
            .files
            .iter()
            .map(|(path, content)| json!({"path": path, "content": content}))
            .collect::<Vec<_>>(),
        "omissions": omissions
            .iter()
            .map(|(name, text)| json!({"name": name, "text": text}))
            .collect::<Vec<_>>(),
        "plainSecrets": plain
            .iter()
            .map(|one| json!({"name": one.name, "pointer": one.pointer}))
            .collect::<Vec<_>>(),
        "secretsLeftOut": left_out,
    });
    match written.stdout {
        Some(content) if !out.json && !out.silent => print(&content)?,
        _ => out.emit(&report, || {
            let paths = written.files.iter().filter_map(|(path, _)| path.as_ref());
            let lines: Vec<_> = paths
                .map(|path| format!("Wrote {}", path.display()))
                .collect();
            lines.join("\n")
        })?,
    }
    Ok(0)
}

struct Placed {
    /// The paths written, or the content when nothing is written to disk.
    files: Vec<(Option<PathBuf>, Option<String>)>,
    stdout: Option<Vec<u8>>,
}

fn place(
    writer: &dyn Writer,
    gathered: &Gathered,
    files: Vec<OutFile>,
    target: &OutputArgs,
) -> Result<Placed> {
    let single = files.len() == 1 && !writer.is_archive();
    let Some(path) = &target.output else {
        if !single {
            let names: Vec<_> = files.iter().map(|file| file.path.as_str()).collect();
            return Err(Fail::usage(format!(
                "the result has {} files ({}); add -o <FOLDER> or --zip -o <FILE>",
                files.len(),
                names.join(", ")
            ))
            .into());
        }
        let bytes = files.into_iter().next().map(|file| file.bytes);
        let bytes = bytes.unwrap_or_default();
        let text = String::from_utf8_lossy(&bytes).into_owned();
        return Ok(Placed {
            files: vec![(None, Some(text))],
            stdout: Some(bytes),
        });
    };
    let zipped = path.extension().is_some_and(|end| end == "zip");
    // apivo YAML files are readable as a folder, so only zip them when the user wants a ZIP.
    let unpacked = writer.id() == OWN && !zipped;
    let targets = if target.zip || writer.is_archive() && !unpacked {
        let path = output::inside(path, &format!("{}.zip", file_stem(&gathered.title)));
        vec![(path, archive(&files).map_err(Fail::refused)?)]
    } else if single {
        let file = files.into_iter().next();
        let file = file.map(|file| (output::inside(path, &file.path), file.bytes));
        file.into_iter().collect()
    } else {
        let inside = |file: OutFile| (path.join(&file.path), file.bytes);
        files.into_iter().map(inside).collect()
    };
    if !target.force
        && let Some((taken, _)) = targets.iter().find(|(path, _)| path.exists())
    {
        return Err(Fail::refused(format!(
            "{} already exists; add --force to replace it",
            taken.display()
        ))
        .into());
    }
    let mut written = vec![];
    for (path, bytes) in targets {
        if let Some(folder) = path.parent().filter(|one| !one.as_os_str().is_empty()) {
            std::fs::create_dir_all(folder)
                .map_err(|error| Fail::refused(format!("{}: {error}", folder.display())))?;
        }
        output::save(&path, Access::Shared, &bytes)?;
        written.push((Some(path), None));
    }
    Ok(Placed {
        files: written,
        stdout: None,
    })
}

fn options(writer: &dyn Writer, typed: &[String]) -> Result<Map<String, Value>> {
    let mut used = vec![false; typed.len()];
    let chosen = import::chosen(writer.options(), typed, &mut used)?;
    match used.iter().position(|used| !used) {
        None => Ok(chosen),
        Some(at) => Err(Fail::usage(format!(
            "format {} has no option \"{}\"",
            writer.id(),
            typed[at]
        ))
        .into()),
    }
}

/// Hardcoded passwords and tokens in these items or inside them.
pub fn written_in(space: &Space, ids: &[String]) -> Result<Vec<PlainSecret>> {
    if ids.is_empty() {
        return Ok(vec![]);
    }
    let picked = Picked::read(&space.files, Some(ids))?;
    let gathered = export::gather(picked, None, Allowed::default(), Redactor::new())?;
    let mut found = export::plain_secrets(&gathered, &space.judge()?, writer(OWN)?)?;
    // Gathering one request brings its parents, which are not what was asked about.
    found.retain(|one| {
        let line = space.files.lineage(&one.item);
        line.iter().any(|above| ids.contains(&above.id))
    });
    Ok(found)
}

/// Where a secret string is, by the names users see in the app.
pub fn spot(secret: &PlainSecret) -> String {
    let part = match secret.part {
        PlainPart::Header => "header",
        PlainPart::Param => "param",
        PlainPart::Auth => "authorization",
        PlainPart::Url => "URL",
        PlainPart::Body => "body",
        PlainPart::FormField => "form field",
        PlainPart::ScriptBefore => "pre-request script",
        PlainPart::ScriptAfter => "post-response script",
        PlainPart::Check => "test table",
        PlainPart::Example => "example",
        PlainPart::Variable => "variable",
        PlainPart::Message => "message",
        PlainPart::Proxy => "proxy",
        PlainPart::Text => "name or description",
    };
    let field = match secret.field.as_str() {
        "" => String::new(),
        field => format!(" {field}"),
    };
    format!("{}: {part}{field}", secret.name)
}
