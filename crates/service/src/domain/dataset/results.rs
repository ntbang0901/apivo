//! Đọc kết quả theo trang, xuất ra file và bỏ khi đóng tab.

use std::{path::PathBuf, sync::Arc};

use s1post_dataset::{Cell, Column, Format, RowReader, Sink, Trouble, export};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::query::Statement;
use crate::{
    ApiError,
    ctx::Ctx,
    domain::response::listing::{
        LONGEST_CELL, MOST_ROWS, TableCell, TableCellKind, TableRow, head,
    },
    route::Route,
    space::lock,
};

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("dataset.rows", rows),
        Route::new("dataset.row", row),
        Route::new("dataset.save", save),
        Route::new("dataset.close", close),
    ]
}

/// Câu đã tạo ra một kết quả.
pub(crate) struct Kept {
    statement: Statement,
}

impl Kept {
    pub fn new(statement: Statement) -> Self {
        Self { statement }
    }
}

pub(super) fn forget(ctx: &Ctx, result: &str) {
    lock(&ctx.app.datasets().kept).remove(result);
    ctx.app.datasets().results().remove(result);
}

fn known(ctx: &Ctx, result: &str) -> Result<(Arc<Kept>, PathBuf), ApiError> {
    let kept = lock(&ctx.app.datasets().kept).get(result).cloned();
    let kept = kept.ok_or_else(|| ApiError::not_found("kết quả này đã bỏ, hãy chạy lại câu"))?;
    Ok((kept, ctx.app.datasets().results().path(result)))
}

pub(super) fn cells_of(index: u64, columns: &[Column], cells: &[Cell]) -> TableRow {
    let cell = |at: usize| {
        let value = cells.get(at).unwrap_or(&Cell::Null);
        let (kind, text) = match value {
            Cell::Null => (TableCellKind::Word, "NULL".to_owned()),
            Cell::Bool(_) | Cell::Int(_) | Cell::Real(_) => (TableCellKind::Word, value.to_text()),
            Cell::Text(text) if columns[at].kind == "json" => (TableCellKind::Nested, text.clone()),
            Cell::Text(text) => (TableCellKind::Text, text.clone()),
            Cell::Bytes(bytes) => (TableCellKind::Word, format!("{} byte", bytes.len())),
        };
        let (text, cut) = head(&text, LONGEST_CELL);
        TableCell { kind, text, cut }
    };
    TableRow {
        index: usize::try_from(index).unwrap_or(usize::MAX),
        cells: (0..columns.len()).map(cell).collect(),
    }
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct ReadDatasetRows {
    result: String,
    /// Số thứ tự của cột dùng để xếp.
    sort: Option<usize>,
    #[serde(default)]
    descending: bool,
    /// Chỉ giữ những dòng có chứa chữ này.
    #[serde(default)]
    filter: String,
    from: usize,
    count: usize,
}

/// Cùng hình dạng với `response.table`, thêm kiểu cột và việc kết quả bị cắt.
#[derive(Serialize, TS)]
struct DatasetRowPage {
    columns: Vec<String>,
    kinds: Vec<String>,
    rows: usize,
    found: usize,
    page: Vec<TableRow>,
    /// Câu còn dòng nữa nhưng màn hình chỉ giữ `rows` dòng.
    truncated: bool,
}

async fn rows(ctx: Ctx, params: ReadDatasetRows) -> Result<DatasetRowPage, ApiError> {
    let (_, db) = known(&ctx, &params.result)?;
    let sort = params.sort.map(|column| (column, params.descending));
    let count = params.count.min(MOST_ROWS);
    let page = tokio::task::spawn_blocking(move || {
        s1post_dataset::page(&db, params.from as u64, count as u64, sort, &params.filter)
    })
    .await??;
    let (columns, kinds) = page
        .columns
        .iter()
        .map(|column| (column.name.clone(), column.kind.clone()))
        .unzip();
    Ok(DatasetRowPage {
        columns,
        kinds,
        rows: usize::try_from(page.rows).unwrap_or(usize::MAX),
        found: usize::try_from(page.found).unwrap_or(usize::MAX),
        page: page
            .page
            .iter()
            .map(|(index, cells)| cells_of(*index, &page.columns, cells))
            .collect(),
        truncated: page.truncated,
    })
}

#[derive(Deserialize, TS)]
struct ReadDatasetRow {
    result: String,
    index: u32,
}

/// Mọi ô của một dòng, nguyên vẹn và đúng kiểu.
async fn row(ctx: Ctx, params: ReadDatasetRow) -> Result<Vec<Value>, ApiError> {
    let (_, db) = known(&ctx, &params.result)?;
    let cells =
        tokio::task::spawn_blocking(move || RowReader::open(&db)?.row(u64::from(params.index)))
            .await??;
    Ok(cells.iter().map(Cell::to_json).collect())
}

#[derive(Clone, Copy, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
enum DatasetExport {
    Csv,
    Json,
    Ndjson,
    Sql,
}

impl From<DatasetExport> for Format {
    fn from(format: DatasetExport) -> Self {
        match format {
            DatasetExport::Csv => Self::Csv,
            DatasetExport::Json => Self::Json,
            DatasetExport::Ndjson => Self::Ndjson,
            DatasetExport::Sql => Self::Sql,
        }
    }
}

#[derive(Deserialize, TS)]
struct ExportDataset {
    result: String,
    path: String,
    format: DatasetExport,
}

#[derive(Serialize, TS)]
struct DatasetExported {
    rows: f64,
}

/// Ghi vào file tạm bên cạnh rồi mới đổi tên, để hỏng giữa chừng thì file cũ còn nguyên.
pub(super) fn write_table(
    path: &std::path::Path,
    format: Format,
    fill: impl FnOnce(&mut dyn Sink) -> Result<(), Trouble>,
) -> Result<u64, ApiError> {
    let unwritten =
        |error: std::io::Error| ApiError::refused(format!("không ghi được file: {error}"));
    let folder = path
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty());
    let folder = folder.ok_or_else(|| ApiError::invalid("cần đường dẫn đầy đủ của file"))?;
    let temporary = tempfile::NamedTempFile::new_in(folder).map_err(unwritten)?;
    let table = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut out = export(temporary.path(), format, &table)?;
    fill(&mut out)?;
    let rows = out.finish()?;
    temporary
        .persist(path)
        .map_err(|error| unwritten(error.error))?;
    Ok(rows)
}

async fn save(ctx: Ctx, params: ExportDataset) -> Result<DatasetExported, ApiError> {
    let (kept, db) = known(&ctx, &params.result)?;
    let cache = ctx.dataset_cache();
    let path = PathBuf::from(params.path);
    let format = params.format.into();
    let rows = tokio::task::spawn_blocking(move || {
        write_table(&path, format, |out| {
            let cut = s1post_dataset::page(&db, 0, 0, None, "")?.truncated;
            if cut {
                kept.statement
                    .run(&cache, &Arc::default(), out, &mut |_, _, _| {})
            } else {
                RowReader::open(&db)?.replay(out)
            }
        })
    })
    .await??;
    Ok(DatasetExported { rows: rows as f64 })
}

#[derive(Deserialize, TS)]
struct CloseDataset {
    result: String,
}

async fn close(ctx: Ctx, params: CloseDataset) -> Result<(), ApiError> {
    forget(&ctx, &params.result);
    Ok(())
}
