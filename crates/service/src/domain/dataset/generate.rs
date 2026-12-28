//! Sinh dữ liệu thử: xem trước vài dòng, hoặc ghi ra file.

use std::sync::Arc;

use s1post_dataset::{Cell, Column, Format, Generated, Sink, Trouble, generate, keep};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::results::write_table;
use crate::{ApiError, ctx::Ctx, route::Route};

const PREVIEW: u64 = 10;

pub(super) fn routes() -> Vec<Route> {
    vec![Route::new("dataset.generate", run)]
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct GenerateData {
    columns: Vec<Generated>,
    rows: u32,
    /// Cùng số này thì ra cùng dữ liệu; bỏ trống thì mỗi lần một khác.
    seed: Option<u32>,
    /// Tên file ghi vào `datasets/files`, không ghi đè file đang có. Đuôi file chọn dạng.
    name: Option<String>,
    /// Đường dẫn đầy đủ của file ghi ra ngoài workspace, thay cho `name`. Thiếu cả hai là chỉ xem
    /// trước.
    to: Option<String>,
    /// ID để hủy giữa chừng bằng `dataset.cancel`.
    job: Option<String>,
}

#[derive(Serialize, TS)]
struct GeneratedData {
    seed: u32,
    rows: u32,
    /// Vài dòng đầu.
    #[ts(type = "unknown[][]")]
    preview: Vec<Vec<Value>>,
    path: Option<String>,
}

/// Giữ vài dòng đầu để xem, đồng thời đẩy mọi dòng sang file nếu có.
struct Peek<'a> {
    preview: Vec<Vec<Value>>,
    file: Option<&'a mut dyn Sink>,
}

impl Sink for Peek<'_> {
    fn column(&mut self, column: Column) -> Result<(), Trouble> {
        match &mut self.file {
            Some(file) => file.column(column),
            None => Ok(()),
        }
    }

    fn row(&mut self, cells: Vec<Cell>) -> Result<bool, Trouble> {
        if (self.preview.len() as u64) < PREVIEW {
            self.preview.push(cells.iter().map(Cell::to_json).collect());
        }
        match &mut self.file {
            Some(file) => file.row(cells),
            None => Ok(true),
        }
    }
}

async fn run(ctx: Ctx, params: GenerateData) -> Result<GeneratedData, ApiError> {
    let seed = params.seed.unwrap_or_else(|| {
        std::time::UNIX_EPOCH
            .elapsed()
            .unwrap_or_default()
            .subsec_nanos()
    });
    let root = ctx.space()?.root.clone();
    let job = params.job;
    let stop = match &job {
        Some(job) => ctx.app.datasets().begin(job),
        None => Arc::default(),
    };
    let made = tokio::task::spawn_blocking(move || {
        let mut preview = vec![];
        let columns = params.columns;
        let kept = |name: String| {
            keep(&root, &name, |target| {
                Ok(target.symlink_metadata().is_err())
            })
            .map_err(|error| ApiError::refused(format!("could not create the file: {error}")))
        };
        let name = params.name.filter(|name| !name.trim().is_empty());
        let given = match params.to {
            Some(path) => Some(path),
            None => name.map(kept).transpose()?,
        };
        let (rows, path) = match given {
            None => {
                let mut peek = Peek {
                    preview: vec![],
                    file: None,
                };
                let count = u64::from(params.rows).min(PREVIEW);
                generate(&columns, count, seed.into(), &stop, &mut peek)?;
                preview = peek.preview;
                (params.rows, None)
            }
            Some(path) => {
                let file = root.join(&path);
                write_table(&file, Format::of(&file), |out| {
                    let mut peek = Peek {
                        preview: vec![],
                        file: Some(out),
                    };
                    let done =
                        generate(&columns, params.rows.into(), seed.into(), &stop, &mut peek);
                    preview = peek.preview;
                    done
                })?;
                (params.rows, Some(path))
            }
        };
        Ok(GeneratedData {
            seed,
            rows,
            preview,
            path,
        })
    })
    .await;
    if let Some(job) = job {
        ctx.app.datasets().finish(&job);
    }
    made?
}
