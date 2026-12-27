//! `pm.datasets`: nơi gọi đưa dataset vào, engine chỉ chuyển lời gọi của script tới đó.

use std::fmt;

use async_trait::async_trait;
use s1post_script::DatasetQuery;
use serde_json::Value;

#[async_trait]
pub trait Datasets: fmt::Debug + Send + Sync {
    /// Chạy một câu và giữ kết quả để script đọc từng phần.
    async fn open(&self, query: DatasetQuery) -> Opened;

    /// Phần dòng kế tiếp. Lỗi là câu nói cho người dùng.
    async fn next(&self, cursor: u32) -> Result<Batch, String>;

    /// Script không đọc tiếp nữa.
    fn close(&self, cursor: u32);
}

/// Câu đã hỏi, kể cả khi hỏng.
#[derive(Debug)]
pub struct Opened {
    /// Tên dataset tìm được, không tìm được thì là chữ script đã đưa.
    pub dataset: String,
    pub source: Option<String>,
    /// Chữ SQL như đã viết, chưa thay gì.
    pub sql: String,
    pub result: Result<Cursor, String>,
}

#[derive(Debug)]
pub struct Cursor {
    pub id: u32,
    pub columns: Vec<String>,
    /// Số dòng của cả kết quả.
    pub rows: u64,
    pub first: Batch,
}

#[derive(Debug)]
pub struct Batch {
    /// Mỗi dòng là một object theo tên cột.
    pub rows: Vec<Value>,
    pub done: bool,
}
