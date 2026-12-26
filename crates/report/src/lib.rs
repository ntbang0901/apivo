//! Khuôn của các báo cáo. App và dòng lệnh giữ kết quả theo hai cách khác nhau, nhưng file ghi ra
//! phải giống nhau, nên cả hai cùng đổ dữ liệu vào đây.

mod html;
pub mod junit;

use std::time::SystemTime;

use time::{
    OffsetDateTime, UtcOffset, format_description::BorrowedFormatItem, macros::format_description,
};

pub use html::page;

const ISO: &[BorrowedFormatItem<'_>] =
    format_description!("[year]-[month]-[day]T[hour]:[minute]:[second].[subsecond digits:3]Z");

/// Giờ UTC dạng `2025-01-02T03:04:05.678Z`.
pub fn iso(at: SystemTime) -> String {
    let at = OffsetDateTime::from(at).to_offset(UtcOffset::UTC);
    at.format(ISO).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn times_are_written_for_machines() {
        let at = SystemTime::UNIX_EPOCH + Duration::from_millis(1_735_787_045_678);
        assert_eq!(iso(at), "2025-01-02T03:04:05.678Z");
    }
}
