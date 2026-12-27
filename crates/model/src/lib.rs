//! Đọc và ghi collection, environment của Postman; thay biến; đổi URL người dùng gõ thành URL gửi đi.
//!
//! Crate này không gọi mạng. Bộ đọc khoan dung hơn schema: file thật thường thiếu trường,
//! hoặc dùng chuỗi ở chỗ schema ghi object.

mod auth;
mod body;
mod collection;
mod dotenv;
mod json;
mod param;
mod request;
mod rows;
mod scope;
mod substitute;
mod text;
mod url;

use serde_json::{Map, Value};

pub use body::{BodyDef, BodyMode, FileSource, FormContent, FormPart, GraphQl};
pub use collection::{CallDef, Collection, Event, Folder, Item, Listen, Node, PROXY_KEY, Settings};
pub use dotenv::parse_dotenv;
pub use param::Param;
pub use request::RequestDef;
pub use rows::{RowFormat, parse_csv_text, parse_rows, uneven_lines};
pub use scope::{ScopeFile, parse_scope, scope_to_value};
pub use substitute::{Lookup, substitute, variable_names};
pub use url::{Encoding, UrlDef, UrlError};

#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    #[error("file không phải JSON hợp lệ: sai ở dòng {}, cột {}", .0.line(), .0.column())]
    Json(#[from] serde_json::Error),
    /// File đọc được nhưng không đúng loại cần, kèm lý do cho người dùng.
    #[error("{0}")]
    Shape(String),
}

/// Khóa lạ gặp khi đọc. Giữ lại để ghi ra không làm mất dữ liệu của người dùng.
///
/// Khóa lạ nằm sâu hơn một cấp (trong `info`, `script`, `auth`, `options`, `graphql`, `file`)
/// được để dưới đúng tên khóa cha; lúc ghi chúng được trộn về chỗ cũ.
pub type Extra = Map<String, Value>;
