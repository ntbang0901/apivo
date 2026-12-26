//! Đọc file dữ liệu theo dòng. Xem trước dùng đúng đường đọc của lúc nạp, chỉ dừng sớm.

mod csv;
mod json;
mod sheet;

use std::{
    fs::File,
    io::Read as _,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

use s1post_store::ReadOptions;
use serde::Serialize;
use ts_rs::TS;

use crate::{
    Cell, Column, Sink, Trouble,
    kinds::{self, Seen},
};

/// Số dòng của bản xem trước.
const PREVIEW: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "DataFileKind")]
pub enum FileKind {
    Csv,
    Json,
    Sheet,
}

/// Việc đọc một file: báo tiến độ tính bằng byte và dừng khi được bảo.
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
    /// Số dòng CSV có số ô khác dòng tên cột.
    pub ragged: u64,
    /// Cách đọc đã dùng, đủ cả những gì người dùng không chỉ định.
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
                "chưa đọc được file Numbers, hãy xuất ra xlsx hoặc csv",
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
            "không thấy file {shown}. File đã bị xóa, đổi tên hoặc chưa kéo về từ Git"
        ));
    }
    Trouble::file(format!("không đọc được file {shown}: {error}"))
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

/// Tên cột không trống và không trùng, kể cả khi chỉ khác hoa thường, vì SQL coi đó là một.
#[derive(Default)]
pub(crate) struct Names(std::collections::HashSet<String>);

impl Names {
    pub fn take(&mut self, wanted: &str, at: usize) -> String {
        let wanted = wanted.trim();
        let base = if wanted.is_empty() {
            format!("cột_{}", at + 1)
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

/// SQLite cho 2000 cột một bảng, trừ một cột để đánh số dòng của kết quả.
const MOST_COLUMNS: usize = 1999;

/// Cột thứ `at` còn chỗ không.
fn room(at: usize) -> Result<(), Trouble> {
    if at < MOST_COLUMNS {
        return Ok(());
    }
    Err(Trouble::file(
        "file có hơn 1.999 cột, một bảng không giữ hết được. Hãy bớt cột rồi thử lại",
    ))
}

/// Phần đầu của file và cách đọc đoán được, để người dùng xem và sửa trước khi thêm.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "DatasetLook")]
pub struct Look {
    pub kind: FileKind,
    /// Đủ cả những gì app tự đoán.
    pub options: ReadOptions,
    pub sheets: Vec<String>,
    pub columns: Vec<Column>,
    #[ts(type = "unknown[][]")]
    pub rows: Vec<Vec<Cell>>,
    /// Số dòng lệch ô trong phần đã xem.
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
    let forced: Vec<_> = (columns.iter())
        .map(|column| kinds::chosen(options, &column.name))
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
        // Kiểu người dùng đã ép, hoặc kiểu nguồn khai sẵn, thắng kiểu đoán.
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
