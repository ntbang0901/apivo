use std::time::{Duration, SystemTime};

pub use s1post_report::iso;
use time::{
    OffsetDateTime, UtcOffset, format_description::BorrowedFormatItem, macros::format_description,
};

const FILE_NAME: &[BorrowedFormatItem<'_>] =
    format_description!("[year][month][day]-[hour][minute][second]");
const TIME_OF_DAY: &[BorrowedFormatItem<'_>] = format_description!("[hour]:[minute]:[second]");

/// Local time, written solid for use in a file name.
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
    // Microseconds are enough; anything finer only makes the number longer.
    time.as_micros() as f64 / 1000.0
}

#[cfg(test)]
mod tests {
    use time::macros::offset;

    use super::*;

    #[test]
    fn times_are_written_for_machines_and_for_people() {
        let at = SystemTime::UNIX_EPOCH + Duration::from_millis(1_735_787_045_678);
        assert_eq!(for_file_name(at, offset!(+7)), "20250102-100405");
        assert_eq!(time_of_day(at, offset!(+7)), "10:04:05");
        assert_eq!(millis(Duration::from_nanos(1_234_567)), 1.234);
    }
}
