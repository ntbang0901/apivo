//! Data files for iterations.

use std::{
    io::ErrorKind,
    path::{Path, PathBuf},
};

use s1post_core::Scope;
use s1post_model::{ModelError, RowFormat, parse_rows, uneven_lines};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::{ApiError, ctx::Ctx};

/// Preview rows.
const SHOWN: usize = 100;

#[derive(Deserialize, TS)]
pub(super) struct ReadData {
    /// Absolute, or relative to the workspace.
    path: String,
}

#[derive(Debug, Serialize, TS)]
pub(super) struct RunData {
    /// The path to remember: relative to the workspace when the file is inside it.
    path: String,
    columns: Vec<String>,
    /// First rows, one value per column of `columns`. `null` means this row lacks the cell.
    rows: Vec<Vec<Option<Value>>>,
    total: usize,
    /// The first CSV row whose cell count differs, and how many such rows.
    uneven: Option<UnevenLines>,
}

#[derive(Debug, Serialize, TS)]
pub(super) struct UnevenLines {
    first: usize,
    count: usize,
}

pub(super) async fn read(ctx: Ctx, params: ReadData) -> Result<RunData, ApiError> {
    let root = ctx.space()?.root.clone();
    tokio::task::spawn_blocking(move || {
        let File { rows, uneven } = open(&root, &params.path)?;
        let mut columns: Vec<String> = vec![];
        for variable in rows.iter().take(SHOWN).flat_map(|row| &row.values) {
            if !columns.contains(&variable.key) {
                columns.push(variable.key.clone());
            }
        }
        let cells = |row: &Scope| {
            let cell = |name: &String| row.get(name).cloned();
            columns.iter().map(cell).collect()
        };
        Ok(RunData {
            path: portable(&root, &params.path),
            rows: rows.iter().take(SHOWN).map(cells).collect(),
            total: rows.len(),
            uneven: uneven.first().map(|first| UnevenLines {
                first: *first,
                count: uneven.len(),
            }),
            columns,
        })
    })
    .await?
}

pub(crate) fn rows(root: &Path, path: &str) -> Result<Vec<Scope>, ApiError> {
    Ok(open(root, path)?.rows)
}

struct File {
    rows: Vec<Scope>,
    uneven: Vec<usize>,
}

fn open(root: &Path, path: &str) -> Result<File, ApiError> {
    let refused = |error: ModelError| ApiError::refused(error.to_string());
    let place = root.join(path);
    let text = std::fs::read(&place).map_err(|error| {
        ApiError::refused(if error.kind() == ErrorKind::NotFound {
            format!("cannot find the file {path}. It was deleted, renamed or moved")
        } else {
            format!("could not read {}: {error}", place.display())
        })
    })?;
    let format = RowFormat::guess(&place, &text);
    let rows = parse_rows(&text, format).map_err(refused)?;
    if rows.is_empty() {
        return Err(ApiError::refused("the file has no data rows"));
    }
    let uneven = match format {
        RowFormat::Csv => uneven_lines(&text).map_err(refused)?,
        RowFormat::Json => vec![],
    };
    Ok(File { rows, uneven })
}

/// Teammates keep the workspace elsewhere, so a file inside it is remembered relative to it.
fn portable(root: &Path, path: &str) -> String {
    let real = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_owned());
    let place = real(&root.join(path));
    match place.strip_prefix(real(root)) {
        Ok(inside) => {
            let parts = inside.iter().map(|part| part.to_string_lossy());
            parts.collect::<Vec<_>>().join("/")
        }
        Err(_) => PathBuf::from(path).to_string_lossy().into_owned(),
    }
}
