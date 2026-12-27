//! Dataset: nạp file CSV, JSON, bảng tính thành bảng SQLite rồi hỏi bằng SQL. App, dòng lệnh và
//! lần chạy collection dùng chung crate này; nó không biết giao diện hay cách tìm biến.

mod cache;
mod cell;
mod export;
mod generate;
mod head;
mod keep;
mod kinds;
mod names;
mod pages;
mod query;
mod read;
mod results;
mod rows;
mod sample;
mod script;
pub mod sql;
mod variables;

use std::time::Duration;

use s1post_store::{DatasetDoc, SourceDoc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use cache::{Cache, Files, Loaded, Progress, private_dir, resolve};
pub use cell::Cell;
pub use export::{Format, export};
pub use generate::{Generated, MOST_GENERATED, generate};
pub use head::first_rows;
pub use keep::{copy_into, keep, keep_copy, rename_source, safe_name, same_content};
pub use kinds::{cell_of_json, cell_of_text};
pub use names::{NameKind, Named, ids, names};
pub use pages::{Arranged, Order, Page, page};
pub use query::{Query, ask, check};
pub use read::{Look, look};
pub use results::{ResultStore, RowReader, Writer, shape};
pub use rows::{RowsOf, ViewRows, view_rows};
pub use sample::{SAMPLE_CSV, SAMPLE_FILE};
pub use script::{Given, ScriptData, Shown};
pub use variables::Known;

/// Dataset theo ID, không có thì theo tên không kể hoa thường. Lỗi là những cái cùng tên, rỗng là không
/// có cái nào.
pub fn chosen<T>(
    all: impl IntoIterator<Item = T>,
    wanted: &str,
    key: impl Fn(&T) -> (&str, &str),
) -> Result<T, Vec<T>> {
    let lower = wanted.to_lowercase();
    let mut found: Vec<T> = all
        .into_iter()
        .filter(|one| key(one).0 == wanted || key(one).1.to_lowercase() == lower)
        .collect();
    if let Some(at) = found.iter().position(|one| key(one).0 == wanted) {
        return Ok(found.swap_remove(at));
    }
    match found.len() {
        1 => Ok(found.remove(0)),
        _ => Err(found),
    }
}

/// Câu SQL của một view, tìm theo ID hoặc tên. Tên hay ID của nguồn thì là mọi dòng của nguồn đó.
pub fn view_sql(dataset: &DatasetDoc, wanted: &str) -> Result<String, Trouble> {
    if let Some(view) = dataset.view(wanted) {
        return Ok(view.query.clone());
    }
    if let Some(source) = dataset.source(wanted) {
        return Ok(format!("SELECT * FROM {}", sql::quote_name(&source.name)));
    }
    Err(Trouble::missing(format!(
        "dataset {} không có view nào tên {wanted}",
        dataset.name
    )))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(rename = "DatasetColumn")]
pub struct Column {
    pub name: String,
    /// Để hiện: `integer`, `number`, `text`, `boolean`, `json`, hoặc kiểu của CSDL.
    pub kind: String,
}

/// Nơi nhận các dòng của một file hay của một câu hỏi. Cột mới luôn được thêm ở cuối, trước dòng
/// đầu tiên dùng tới nó.
pub trait Sink {
    fn column(&mut self, column: Column) -> Result<(), Trouble>;
    /// Ít ô hơn số cột là những cột cuối không có giá trị. `false` là đủ rồi, đừng đọc tiếp.
    fn row(&mut self, cells: Vec<Cell>) -> Result<bool, Trouble>;
}

/// Câu hỏi gửi thẳng tới một CSDL.
pub struct Ask {
    pub sql: String,
    pub params: Vec<Cell>,
    pub limit: Option<u64>,
    pub timeout: Option<Duration>,
    pub write: bool,
}

pub struct Answer {
    pub columns: Vec<Column>,
    /// Mỗi phần tối đa 500 dòng. Bỏ đầu nhận là việc đọc phải dừng.
    pub rows: tokio::sync::mpsc::Receiver<Result<Vec<Vec<Cell>>, Trouble>>,
    /// Số dòng bị sửa, chỉ có khi câu lệnh ghi.
    pub changed: Option<u64>,
}

/// Nguồn nằm ở CSDL. Chưa có loại nguồn nào như vậy.
#[async_trait::async_trait]
pub trait Live: Send + Sync {
    async fn ask(&self, source: &SourceDoc, ask: Ask) -> Result<Answer, Trouble>;
    /// Cả bảng, để nạp vào đệm.
    async fn table(&self, source: &SourceDoc) -> Result<Answer, Trouble>;
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct Trouble {
    pub kind: TroubleKind,
    pub message: String,
    /// Vị trí ký tự trong câu người dùng gõ.
    pub at: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum TroubleKind {
    Missing,
    File,
    Sql,
    Refused,
    Connect,
    Login,
    Tls,
    Tunnel,
    Timeout,
    Stopped,
    TooBig,
    Other,
}

impl Trouble {
    pub fn new(kind: TroubleKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            at: None,
        }
    }

    pub fn missing(message: impl Into<String>) -> Self {
        Self::new(TroubleKind::Missing, message)
    }

    pub fn file(message: impl Into<String>) -> Self {
        Self::new(TroubleKind::File, message)
    }

    pub fn sql(message: impl Into<String>) -> Self {
        Self::new(TroubleKind::Sql, message)
    }

    pub fn refused(message: impl Into<String>) -> Self {
        Self::new(TroubleKind::Refused, message)
    }

    pub fn stopped() -> Self {
        Self::new(TroubleKind::Stopped, "đã hủy")
    }

    pub fn other(error: impl std::fmt::Display) -> Self {
        Self::new(TroubleKind::Other, error.to_string())
    }
}

impl From<rusqlite::Error> for Trouble {
    fn from(error: rusqlite::Error) -> Self {
        Self::other(format!("lỗi của bản đệm dữ liệu: {error}"))
    }
}
