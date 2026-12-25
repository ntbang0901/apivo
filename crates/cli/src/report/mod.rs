//! Báo cáo của một lần chạy: in ra terminal và ghi ra file.

pub mod files;
pub mod har;
mod html;
mod json;
mod junit;
pub mod ndjson;
pub mod record;
pub mod terminal;

use std::time::{Duration, SystemTime};

use s1post_core::Scopes;
use s1post_model::Collection;
use s1post_runner::RunEnd;

use crate::ledger::Results;

/// Kết quả của một collection, là đầu vào của mọi báo cáo dạng file.
pub struct RunRecord {
    pub collection: Collection,
    /// Biến khi kết thúc.
    pub scopes: Scopes,
    pub started_at: SystemTime,
    pub elapsed: Duration,
    /// Số vòng và số request mỗi vòng theo dự kiến.
    pub iterations: u32,
    pub requests: usize,
    /// `None` khi người dùng dừng giữa chừng.
    pub end: Option<RunEnd>,
    pub results: Results,
}

impl RunRecord {
    pub fn passed(&self) -> bool {
        self.end == Some(RunEnd::Completed) && self.results.failures.is_empty()
    }
}
