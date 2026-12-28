//! Generate fake data from one template per column.

use std::{
    collections::HashSet,
    sync::atomic::{AtomicBool, Ordering},
};

use s1post_dynamic::{Dice, generate_with};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Cell, Column, Sink, Trouble, kinds};

pub const MOST_GENERATED: u64 = 1_000_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "DatasetGenerated")]
pub struct Generated {
    pub name: String,
    /// Text, `{{$randomFullName}}` and the other dynamic variables; `{{$row}}` is the row number.
    pub value: String,
}

enum Part<'a> {
    Text(&'a str),
    Row,
    Dynamic(&'a str),
}

fn parse<'a>(column: &'a Generated) -> Result<Vec<Part<'a>>, Trouble> {
    let unknown = |name: &str| {
        Trouble::file(format!(
            "column {}: there is no {{{{{name}}}}}; only dynamic variables and {{{{$row}}}} work \
             here",
            column.name
        ))
    };
    let mut parts = vec![];
    let mut rest = column.value.as_str();
    while let Some((before, after)) = rest.split_once("{{") {
        let Some((name, after)) = after.split_once("}}") else {
            break;
        };
        if !before.is_empty() {
            parts.push(Part::Text(before));
        }
        let name = name.trim();
        parts.push(match name {
            "$row" => Part::Row,
            name if generate_with(&mut Dice::seeded(0), name).is_some() => Part::Dynamic(name),
            name => return Err(unknown(name)),
        });
        rest = after;
    }
    if !rest.is_empty() {
        parts.push(Part::Text(rest));
    }
    Ok(parts)
}

pub fn generate(
    columns: &[Generated],
    rows: u64,
    seed: u64,
    stop: &AtomicBool,
    sink: &mut dyn Sink,
) -> Result<(), Trouble> {
    if columns.is_empty() || columns.iter().any(|column| column.name.trim().is_empty()) {
        return Err(Trouble::file(
            "every column needs a name, and at least one column is required",
        ));
    }
    let mut names = HashSet::new();
    let twice = |column: &&Generated| !names.insert(column.name.trim().to_lowercase());
    if let Some(column) = columns.iter().find(twice) {
        return Err(Trouble::file(format!(
            "two columns are named {}",
            column.name.trim()
        )));
    }
    if rows > MOST_GENERATED {
        return Err(Trouble::file(
            "at most 1,000,000 rows can be generated at once",
        ));
    }
    let parsed = columns.iter().map(parse).collect::<Result<Vec<_>, _>>()?;
    for column in columns {
        sink.column(Column {
            name: column.name.trim().to_owned(),
            kind: String::new(),
        })?;
    }
    let mut dice = Dice::seeded(seed);
    for row in 1..=rows {
        if row % 1000 == 0 && stop.load(Ordering::Relaxed) {
            return Err(Trouble::stopped());
        }
        let cells = parsed.iter().map(|parts| {
            let text: String = parts
                .iter()
                .map(|part| match part {
                    Part::Text(text) => (*text).to_owned(),
                    Part::Row => row.to_string(),
                    Part::Dynamic(name) => generate_with(&mut dice, name).unwrap_or_default(),
                })
                .collect();
            // A cell holding a single variable keeps its type: a number stays a number, a boolean a boolean.
            match parts.as_slice() {
                [Part::Row | Part::Dynamic(_)] => kinds::number(&text)
                    .or_else(|| kinds::boolean(&text).map(Cell::Bool))
                    .unwrap_or(Cell::Text(text)),
                _ => Cell::Text(text),
            }
        });
        if !sink.row(cells.collect())? {
            break;
        }
    }
    Ok(())
}
