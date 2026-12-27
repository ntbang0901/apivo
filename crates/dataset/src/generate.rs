//! Sinh dữ liệu giả từ một khuôn cho mỗi cột.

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
    /// Chữ, `{{$randomFullName}}` và các biến động khác, `{{$row}}` là số thứ tự dòng.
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
            "cột {}: không có hàm {{{{{name}}}}}, chỉ dùng được biến động và {{{{$row}}}}",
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
        return Err(Trouble::file("mỗi cột phải có tên, và cần ít nhất một cột"));
    }
    let mut names = HashSet::new();
    let twice = |column: &&Generated| !names.insert(column.name.trim().to_lowercase());
    if let Some(column) = columns.iter().find(twice) {
        return Err(Trouble::file(format!(
            "có hai cột cùng tên {}",
            column.name.trim()
        )));
    }
    if rows > MOST_GENERATED {
        return Err(Trouble::file("sinh được tối đa 1.000.000 dòng một lần"));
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
            // Ô chỉ gồm một biến thì giữ kiểu của nó: số ra số, đúng sai ra đúng sai.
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
