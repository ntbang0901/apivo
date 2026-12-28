//! `s1post dataset view` and `query`: saved SQL and typed queries.

use std::{
    io::{self, Write},
    path::Path,
    sync::Arc,
    time::Duration,
};

use anyhow::{Context, Result};
use s1post_core::plural;
use s1post_core::{Scopes, Variable};
use s1post_dataset::{
    Cell, Files, Known, Query, RowReader, Sink, Trouble, ask, check,
    sql::{self, Dialect},
    view_sql,
};
use s1post_http::ClientConfig;
use s1post_store::{ViewDoc, new_id};
use serde_json::{Value, json};

use super::{
    Found, Shelf,
    command::{Out, plain},
    find, save,
};
use crate::{
    args::{CreateViewArgs, ParamArgs, UpdateViewArgs, ViewArgs, ViewCommand},
    load::{self, Loader},
    text::{clean, line, table, widen},
};

/// Longest a query typed on the command line may run.
const TIMEOUT: Duration = Duration::from_secs(600);
/// Column widths come from this many leading rows.
const MEASURED: u64 = 200;

pub(super) async fn command(command: ViewCommand, shelf: &Shelf, out: &Out) -> Result<()> {
    match command {
        ViewCommand::List(args) => list(&find(&args.dataset, None)?, out),
        ViewCommand::Create(args) => create(args, shelf, out),
        ViewCommand::Update(args) => update(args, shelf, out),
        ViewCommand::Delete(args) => delete(&args, out),
        ViewCommand::Run(args) => {
            let found = find(&args.which.dataset, None)?;
            let typed = view_sql(&found.doc, &args.which.view)?;
            answer(&found, &typed, &args.values, shelf, out).await
        }
    }
}

fn list(found: &Found, out: &Out) -> Result<()> {
    let views: Vec<Value> = found
        .doc
        .views
        .iter()
        .map(|view| json!({"id": view.id, "name": view.name, "query": view.query}))
        .collect();
    out.done(json!({"views": views}), || {
        if views.is_empty() {
            return "The dataset has no views yet.\n".to_owned();
        }
        let mut rows = vec![vec!["NAME".to_owned(), "SQL".to_owned(), "ID".to_owned()]];
        rows.extend(views.iter().map(|one| {
            let query: Vec<&str> = one["query"]
                .as_str()
                .unwrap_or("")
                .split_whitespace()
                .collect();
            vec![plain(&one["name"]), query.join(" "), plain(&one["id"])]
        }));
        table(&rows)
    })
}

fn create(args: CreateViewArgs, shelf: &Shelf, out: &Out) -> Result<()> {
    let mut found = find(&args.dataset, None)?;
    let name = args
        .name
        .or(args.view)
        .unwrap_or_default()
        .trim()
        .to_owned();
    if !args.no_validate {
        validate(&found, &args.query, shelf)?;
    }
    let view = ViewDoc {
        id: new_id(),
        name: name.clone(),
        query: args.query,
        ..ViewDoc::default()
    };
    let id = view.id.clone();
    found.doc.views.push(view);
    if let Some(problem) = found.doc.name_clash() {
        return Err(Trouble::refused(problem).into());
    }
    save(&found)?;
    out.done(json!({"id": id, "name": name}), || {
        format!("Saved view {name}.\n")
    })
}

fn update(args: UpdateViewArgs, shelf: &Shelf, out: &Out) -> Result<()> {
    let mut found = find(&args.which.dataset, None)?;
    let id = view_of(&found, &args.which.view)?.id.clone();
    if args.name.is_none() && args.query.is_none() {
        return Err(Trouble::other("nothing to change: give --name or --query").into());
    }
    if let Some(query) = &args.query
        && !args.no_validate
    {
        validate(&found, query, shelf)?;
    }
    let view = found
        .doc
        .views
        .iter_mut()
        .find(|view| view.id == id)
        .context("the dataset no longer has this view")?;
    if let Some(name) = args.name {
        view.name = name.trim().to_owned();
    }
    if let Some(query) = args.query {
        view.query = query;
    }
    let name = view.name.clone();
    if let Some(problem) = found.doc.name_clash() {
        return Err(Trouble::refused(problem).into());
    }
    save(&found)?;
    out.done(json!({"id": id, "name": name}), || {
        format!("Updated view {name}.\n")
    })
}

fn delete(args: &ViewArgs, out: &Out) -> Result<()> {
    let mut found = find(&args.dataset, None)?;
    let view = view_of(&found, &args.view)?.clone();
    found.doc.views.retain(|one| one.id != view.id);
    save(&found)?;
    let data = json!({"id": view.id, "name": view.name, "query": view.query});
    // Print the query again so a mistake can be undone.
    out.done(data, || {
        format!("Deleted view {}. Its query:\n{}\n", view.name, view.query)
    })
}

fn view_of<'a>(found: &'a Found, wanted: &str) -> Result<&'a ViewDoc, Trouble> {
    let view = found.doc.view(wanted);
    view.ok_or_else(|| Trouble::missing(format!("no view is named {wanted}")))
}

/// Prepares the query against real data to catch syntax, table and column errors. Variables and `?` need
/// no values yet.
fn validate(found: &Found, typed: &str, shelf: &Shelf) -> Result<(), Trouble> {
    let wanted = sql::placeholders(typed, Dialect::Sqlite)?;
    let any = |_: &str| Some(String::new());
    let bound = sql::bind(typed, &vec![Cell::Null; wanted], &any, Dialect::Sqlite)?;
    let query = Query {
        dataset: &found.doc,
        files: files(&found.root),
        bound: &bound,
        typed,
        timeout: TIMEOUT,
    };
    check(&shelf.cache(), &query, &Arc::default())
}

/// The user names the dataset, so files outside the workspace are read too.
fn files(root: &Path) -> Files<'_> {
    Files {
        root,
        outside: &|_| true,
    }
}

async fn variables(values: &ParamArgs) -> Result<Scopes> {
    let loader = Loader::new(ClientConfig::default(), true);
    let mut loaded = vec![];
    for path in &values.environment {
        loaded.push(loader.scope(path).await?);
    }
    let mut environment = load::merge(loaded);
    for (name, value) in &values.env_var {
        load::put(&mut environment, Variable::new(name, value.as_str()));
    }
    Ok(Scopes {
        environment,
        ..Scopes::default()
    })
}

/// Runs one query and prints every row.
pub(super) async fn answer(
    found: &Found,
    typed: &str,
    values: &ParamArgs,
    shelf: &Shelf,
    out: &Out,
) -> Result<()> {
    let scopes = variables(values).await?;
    let known = Known::new(&scopes);
    let params: Vec<Cell> = values.params.iter().map(|one| known.param(one)).collect();
    let bound = known.bind(typed, &params)?;
    let query = Query {
        dataset: &found.doc,
        files: files(&found.root),
        bound: &bound,
        typed,
        timeout: TIMEOUT,
    };
    // Hold the result before printing, so a query failing midway leaves no truncated JSON.
    let store = shelf.results();
    let id = new_id();
    if bound.has_secret() {
        store.hold_in_memory(&id)?;
    }
    let mut writer = store.create(&id, u64::from(u32::MAX), Box::new(|_| {}))?;
    ask(
        &shelf.cache(),
        &query,
        &Arc::default(),
        &mut writer,
        &mut |_, _, _| {},
    )?;
    writer.finish()?;
    let reader = RowReader::open(&store.path(&id))?;
    let mut printer = Printer::new(&reader, out.json)?;
    let printed = reader.replay(&mut printer).map_err(anyhow::Error::from);
    printed.and_then(|()| printer.finish())
}

/// Prints each row to stdout without holding the whole table in memory.
struct Printer {
    out: io::BufWriter<io::StdoutLock<'static>>,
    json: bool,
    widths: Vec<usize>,
    rows: u64,
    /// The reading program has closed the pipe.
    closed: bool,
}

impl Printer {
    fn new(reader: &RowReader, json: bool) -> Result<Self> {
        let mut printer = Self {
            out: io::BufWriter::new(io::stdout().lock()),
            json,
            widths: vec![],
            rows: 0,
            closed: false,
        };
        if json {
            printer.write(&format!(
                "{{\"ok\":true,\"columns\":{},\"rows\":[",
                serde_json::to_string(&reader.columns)?
            ));
            return Ok(printer);
        }
        let names: Vec<String> = reader
            .columns
            .iter()
            .map(|column| shown(&column.name))
            .collect();
        widen(&mut printer.widths, &names);
        for at in 0..reader.rows.min(MEASURED) {
            widen(&mut printer.widths, &shown_row(&reader.row(at)?));
        }
        if !names.is_empty() {
            let header = line(&printer.widths, &names);
            printer.write(&header);
        }
        Ok(printer)
    }

    fn write(&mut self, text: &str) {
        if !self.closed && self.out.write_all(text.as_bytes()).is_err() {
            self.closed = true;
        }
    }

    fn finish(mut self) -> Result<()> {
        if self.json {
            let end = format!("],\"rowCount\":{}}}\n", self.rows);
            self.write(&end);
        }
        match self.out.flush() {
            Err(error) if error.kind() != io::ErrorKind::BrokenPipe => {
                Err(error).context("cannot write to stdout")
            }
            _ => {
                if !self.json && !self.closed {
                    let _ = writeln!(io::stderr(), "{}", plural(self.rows, "row"));
                }
                Ok(())
            }
        }
    }
}

impl Sink for Printer {
    fn column(&mut self, _: s1post_dataset::Column) -> Result<(), Trouble> {
        Ok(())
    }

    fn row(&mut self, cells: Vec<Cell>) -> Result<bool, Trouble> {
        let text = if self.json {
            let gap = if self.rows == 0 { "" } else { "," };
            let cells: Vec<Value> = cells.iter().map(Cell::to_json).collect();
            format!("{gap}{}", Value::Array(cells))
        } else {
            line(&self.widths, &shown_row(&cells))
        };
        self.rows += 1;
        self.write(&text);
        Ok(!self.closed)
    }
}

fn shown_row(cells: &[Cell]) -> Vec<String> {
    cells.iter().map(|cell| shown(&cell.to_text())).collect()
}

/// One cell on one line, so data cannot control the terminal.
fn shown(text: &str) -> String {
    clean(text).replace(['\n', '\t'], " ")
}
