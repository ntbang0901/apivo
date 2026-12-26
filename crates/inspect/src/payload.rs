//! Nội dung một tin nhắn: người dùng soạn ở dạng chữ, còn trên đường truyền là byte.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Cách viết nội dung thành chữ.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum PayloadKind {
    #[default]
    Text,
    Json,
    Xml,
    Html,
    /// Byte viết dạng base64.
    Base64,
    /// Byte viết dạng hệ mười sáu.
    Hex,
}
