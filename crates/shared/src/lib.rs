//! Việc app và dòng lệnh cùng làm trên một workspace. Để chung một chỗ thì hai bên không thể xử lý
//! khác nhau, nhất là với giá trị bí mật.

pub mod search;
pub mod trash;
pub mod values;
pub mod workspace;

use s1post_local::DbError;
use s1post_store::StoreError;

/// Lỗi của những việc dùng chung. Câu báo viết cho người dùng.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Db(#[from] DbError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}
