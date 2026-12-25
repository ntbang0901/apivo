//! Đọc tài liệu mô tả API rồi dựng thành collection.

use s1post_exchange::Format;

/// Các định dạng đọc được, cái cụ thể đứng trước cái chung chung.
pub fn formats() -> &'static [&'static dyn Format] {
    &[]
}
