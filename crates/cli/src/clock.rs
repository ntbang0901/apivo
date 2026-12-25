use std::time::{Duration, SystemTime};

use time::{
    OffsetDateTime, UtcOffset, format_description::BorrowedFormatItem, macros::format_description,
};

const ISO: &[BorrowedFormatItem<'_>] =
    format_description!("[year]-[month]-[day]T[hour]:[minute]:[second].[subsecond digits:3]Z");
const FILE_NAME: &[BorrowedFormatItem<'_>] =
    format_description!("[year][month][day]-[hour][minute][second]");
const TIME_OF_DAY: &[BorrowedFormatItem<'_>] = format_description!("[hour]:[minute]:[second]");

/// Giờ UTC dạng `2025-01-02T03:04:05.678Z`.
pub fn iso(at: SystemTime) -> String {
    write(at, UtcOffset::UTC, ISO)
}

/// Giờ của máy, viết liền để đặt tên file.
pub fn for_file_name(at: SystemTime, offset: UtcOffset) -> String {
    write(at, offset, FILE_NAME)
}

pub fn time_of_day(at: SystemTime, offset: UtcOffset) -> String {
    write(at, offset, TIME_OF_DAY)
}

fn write(at: SystemTime, offset: UtcOffset, format: &[BorrowedFormatItem<'_>]) -> String {
    OffsetDateTime::from(at)
        .to_offset(offset)
        .format(format)
        .unwrap_or_default()
}

pub fn millis(time: Duration) -> f64 {
    // Micro giây là đủ, phần sau chỉ làm số dài ra.
    time.as_micros() as f64 / 1000.0
}

#[cfg(test)]
mod tests {
    use time::macros::offset;

    use super::*;

    #[test]
    fn times_are_written_for_machines_and_for_people() {
        let at = SystemTime::UNIX_EPOCH + Duration::from_millis(1_735_787_045_678);
        assert_eq!(iso(at), "2025-01-02T03:04:05.678Z");
        assert_eq!(for_file_name(at, offset!(+7)), "20250102-100405");
        assert_eq!(time_of_day(at, offset!(+7)), "10:04:05");
        assert_eq!(millis(Duration::from_nanos(1_234_567)), 1.234);
    }
}
