//! Read data files row by row. A preview follows the same path as a load, only stopping early.

mod csv;
mod json;
mod sheet;

use std::{
    collections::HashSet,
    fs::File,
    io::Read as _,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

use s1post_store::{ColumnKind, ReadOptions};
use serde::Serialize;
use ts_rs::TS;

use crate::{
    Cell, Column, Sink, Trouble,
    kinds::{self, Seen},
};

/// Rows in a preview.
const PREVIEW: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "DataFileKind")]
pub enum FileKind {
    Csv,
    Json,
    Sheet,
}

/// Reading one file: report progress in bytes and stop when told.
pub(crate) struct Watch<'a> {
    pub stop: &'a AtomicBool,
    pub progress: &'a mut dyn FnMut(u64, u64),
}

impl Watch<'_> {
    pub(crate) fn check(&self) -> Result<(), Trouble> {
        if self.stop.load(Ordering::Relaxed) {
            return Err(Trouble::stopped());
        }
        Ok(())
    }
}

#[derive(Default)]
pub(crate) struct Summary {
    /// CSV rows whose field count differs from the header row.
    pub ragged: u64,
    /// The read options used, including those the user did not set.
    pub used: ReadOptions,
    pub sheets: Vec<String>,
}

pub(crate) fn kind_of(path: &Path) -> Result<FileKind, Trouble> {
    let end = extension(path);
    Ok(match end.as_str() {
        "csv" | "tsv" | "txt" => FileKind::Csv,
        "json" | "ndjson" | "jsonl" => FileKind::Json,
        "xlsx" | "xlsm" | "xlsb" | "xls" | "ods" => FileKind::Sheet,
        "numbers" => {
            return Err(Trouble::file(
                "Numbers files are not supported yet; export to xlsx or csv",
            ));
        }
        _ => {
            let mut head = [0; 512];
            let count = open(path)?
                .read(&mut head)
                .map_err(|error| failed(path, error))?;
            match head[..count]
                .iter()
                .find(|byte| !byte.is_ascii_whitespace())
            {
                Some(b'{' | b'[') => FileKind::Json,
                _ => FileKind::Csv,
            }
        }
    })
}

pub(crate) fn extension(path: &Path) -> String {
    let end = path.extension().and_then(|end| end.to_str());
    end.unwrap_or_default().to_ascii_lowercase()
}

pub(crate) fn open(path: &Path) -> Result<File, Trouble> {
    File::open(path).map_err(|error| failed(path, error))
}

pub(crate) fn failed(path: &Path, error: std::io::Error) -> Trouble {
    let shown = path.display();
    if error.kind() == std::io::ErrorKind::NotFound {
        return Trouble::missing(format!(
            "file {shown} not found. It was deleted, renamed or not pulled from Git yet"
        ));
    }
    Trouble::file(format!("could not read file {shown}: {error}"))
}

pub(crate) fn read(
    path: &Path,
    options: &ReadOptions,
    sink: &mut dyn Sink,
    watch: &mut Watch<'_>,
) -> Result<(FileKind, Summary), Trouble> {
    let kind = kind_of(path)?;
    let summary = match kind {
        FileKind::Csv => csv::read(path, options, sink, watch),
        FileKind::Json => json::read(path, options, sink, watch),
        FileKind::Sheet => sheet::read(path, options, sink, watch),
    }?;
    Ok((kind, summary))
}

/// What the column `name` at position `at` was called while the names given to unnamed columns were
/// Vietnamese. Saved queries, views and forced kinds may still use it.
pub(crate) fn former_name(name: &str, at: usize) -> Option<String> {
    let made_from = |base: &str| {
        name.strip_prefix(base).is_some_and(|rest| {
            let digits = |n: &str| !n.is_empty() && n.bytes().all(|byte| byte.is_ascii_digit());
            rest.is_empty() || rest.strip_prefix('_').is_some_and(digits)
        })
    };
    if made_from(&format!("column_{}", at + 1)) {
        Some(format!("cột_{}", at + 1))
    } else {
        made_from("other_keys").then(|| "khóa_khác".to_owned())
    }
}

/// The former name of each column that had one, by position in `names`. `at` tells where a column stood in
/// its source.
pub(crate) fn former_names(
    names: &[&str],
    at: impl Fn(usize, &str) -> usize,
) -> Vec<(usize, String)> {
    let mut taken: HashSet<String> = names.iter().map(|name| name.to_lowercase()).collect();
    let former = |(place, name): (usize, &&str)| {
        let base = former_name(name, at(place, name))?;
        let mut name = base.clone();
        let mut number = 2;
        // A header of the file may already have the former name.
        while !taken.insert(name.to_lowercase()) {
            name = format!("{base}_{number}");
            number += 1;
        }
        Some((place, name))
    };
    names.iter().enumerate().filter_map(former).collect()
}

/// Where a column of a query result stood in its source, going by the name it was given there.
pub(crate) fn place_in_source(name: &str) -> usize {
    let number = name.strip_prefix("column_").and_then(|rest| {
        let digits = rest.split('_').next()?;
        digits.parse::<usize>().ok()
    });
    number.unwrap_or(1).saturating_sub(1)
}

/// The kind the user forced on the column `name` at position `at`, under this name or its former one.
pub(crate) fn forced_on(options: &ReadOptions, name: &str, at: usize) -> Option<ColumnKind> {
    kinds::chosen(options, name).or_else(|| kinds::chosen(options, &former_name(name, at)?))
}

/// Column names are never empty or repeated, even differing only in case, since SQL treats those as one.
#[derive(Default)]
pub(crate) struct Names(HashSet<String>);

impl Names {
    pub fn take(&mut self, wanted: &str, at: usize) -> String {
        let wanted = wanted.trim();
        let base = if wanted.is_empty() {
            format!("column_{}", at + 1)
        } else {
            wanted.to_owned()
        };
        let mut name = base.clone();
        let mut number = 2;
        while !self.0.insert(name.to_lowercase()) {
            name = format!("{base}_{number}");
            number += 1;
        }
        name
    }
}

/// SQLite allows 2000 columns per table, less one to number the result rows.
const MOST_COLUMNS: usize = 1999;

/// Whether column `at` still fits.
fn room(at: usize) -> Result<(), Trouble> {
    if at < MOST_COLUMNS {
        return Ok(());
    }
    Err(Trouble::file(
        "the file has more than 1,999 columns, too many for one table. Remove some columns and try again",
    ))
}

/// The head of a file and the guessed read options, for the user to check and fix before adding it.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "DatasetLook")]
pub struct Look {
    pub kind: FileKind,
    /// Including everything the app guessed.
    pub options: ReadOptions,
    pub sheets: Vec<String>,
    pub columns: Vec<Column>,
    #[ts(type = "unknown[][]")]
    pub rows: Vec<Vec<Cell>>,
    /// Rows with a different field count within the part seen.
    pub ragged: u32,
    #[ts(type = "number")]
    pub size: u64,
}

#[derive(Default)]
struct Preview {
    columns: Vec<Column>,
    seen: Vec<Seen>,
    rows: Vec<Vec<Cell>>,
}

impl Sink for Preview {
    fn column(&mut self, column: Column) -> Result<(), Trouble> {
        self.columns.push(column);
        self.seen.push(Seen::default());
        Ok(())
    }

    fn row(&mut self, cells: Vec<Cell>) -> Result<bool, Trouble> {
        self.rows.push(cells);
        Ok(self.rows.len() < PREVIEW)
    }
}

pub fn look(path: &Path, options: &ReadOptions, stop: &AtomicBool) -> Result<Look, Trouble> {
    let size = std::fs::metadata(path)
        .map_err(|error| failed(path, error))?
        .len();
    let mut preview = Preview::default();
    let mut watch = Watch {
        stop,
        progress: &mut |_, _| {},
    };
    let (kind, summary) = read(path, options, &mut preview, &mut watch)?;
    let Preview {
        mut columns,
        mut seen,
        mut rows,
    } = preview;
    let forced: Vec<_> = (columns.iter().enumerate())
        .map(|(at, column)| forced_on(options, &column.name, at))
        .collect();
    for row in &mut rows {
        row.resize(columns.len(), Cell::Null);
        for ((cell, seen), forced) in row.iter_mut().zip(&mut seen).zip(&forced) {
            match &*cell {
                Cell::Text(text) if kind == FileKind::Csv => seen.written(text),
                cell => seen.typed(cell),
            }
            if let Some(kind) = forced {
                *cell = kinds::forced(std::mem::replace(cell, Cell::Null), *kind);
            }
        }
    }
    for ((column, seen), forced) in columns.iter_mut().zip(&seen).zip(forced) {
        // A kind the user forced, or one the source declares, beats the inferred one.
        if let Some(chosen) = forced {
            column.kind = format!("{chosen:?}").to_lowercase();
        } else if column.kind.is_empty() {
            column.kind = seen.kind().to_owned();
        }
    }
    Ok(Look {
        kind,
        options: ReadOptions {
            columns: options.columns.clone(),
            ..summary.used
        },
        sheets: summary.sheets,
        columns,
        rows,
        ragged: u32::try_from(summary.ragged).unwrap_or(u32::MAX),
        size,
    })
}

#[cfg(test)]
mod tests;
