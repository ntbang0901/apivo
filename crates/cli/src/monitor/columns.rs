//! The `monitor list` table, with the columns the user chose.

use anyhow::Result;
use s1post_store::Workspace;
use serde_json::Value;

use super::{
    args::{Column, ListArgs},
    session::{Session, id_of, name_of},
    show::{self, Time, table},
};
use crate::text::clean;

const USUAL: [Column; 7] = [
    Column::Name,
    Column::Schedule,
    Column::State,
    Column::Health,
    Column::Last,
    Column::Next,
    Column::Id,
];

fn head(column: Column) -> &'static str {
    match column {
        Column::Name => "NAME",
        Column::State => "ON THIS MACHINE",
        Column::Health => "HEALTH",
        Column::Schedule => "SCHEDULE",
        Column::Last => "LAST RUN",
        Column::Next => "NEXT RUN",
        Column::Collection => "COLLECTION",
        Column::Environment => "ENVIRONMENT",
        Column::Id => "ID",
    }
}

fn name_in(files: &Workspace, id: &str) -> Option<String> {
    let entry = files.get(id).ok()?;
    Some(clean(entry.doc.name()).into_owned())
}

/// Names of the collections holding what the monitor runs.
fn collections(files: &Workspace, monitor: &Value) -> String {
    let targets = monitor["targets"].as_array().into_iter().flatten();
    let mut names: Vec<String> = vec![];
    for id in targets.filter_map(Value::as_str) {
        let top = files.lineage(id).last().map(|entry| entry.id.clone());
        let Some(name) = top.and_then(|top| name_in(files, &top)) else {
            continue;
        };
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names.join(", ")
}

fn cell(column: Column, one: &Value, files: Option<&Workspace>, time: Time) -> String {
    let dash = |text: String| if text.is_empty() { "-".into() } else { text };
    match column {
        Column::Name => name_of(one),
        Column::State => show::state(one).to_owned(),
        Column::Health => show::health(&one["health"]).to_owned(),
        Column::Schedule => show::schedule(&one["schedule"]),
        Column::Last => time.of(&one["last"]["at"]),
        Column::Next => time.of(&one["nextAt"]),
        Column::Collection => dash(files.map_or_else(String::new, |files| collections(files, one))),
        Column::Environment => {
            let id = one["environment"].as_str();
            let name = files.zip(id).and_then(|(files, id)| name_in(files, id));
            name.unwrap_or_else(|| "-".into())
        }
        Column::Id => id_of(one).to_owned(),
    }
}

pub fn table_of(session: &Session, all: &[Value], args: &ListArgs, time: Time) -> Result<String> {
    let columns = match args.columns.is_empty() {
        true => &USUAL[..],
        false => &args.columns,
    };
    let needs_files = [Column::Collection, Column::Environment];
    let files = match columns.iter().any(|column| needs_files.contains(column)) {
        true => Some(session.files()?),
        false => None,
    };
    let mut rows = vec![];
    if !args.no_headers {
        rows.push(columns.iter().map(|one| head(*one).to_owned()).collect());
    }
    rows.extend(all.iter().map(|one| {
        let cells = columns
            .iter()
            .map(|column| cell(*column, one, files.as_ref(), time));
        cells.collect::<Vec<_>>()
    }));
    Ok(table(&rows))
}
