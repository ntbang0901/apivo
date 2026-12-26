//! Đọc giá trị của từng tùy chọn.

use std::{path::PathBuf, time::Duration};

use clap::ValueEnum;

use super::ReporterKind;

fn split_unit(text: &str) -> (&str, &str) {
    let at = text
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(text.len());
    text.split_at(at)
}

/// Số trần là mili giây, giống Newman.
pub fn duration(text: &str) -> Result<Duration, String> {
    let (number, unit) = split_unit(text);
    let seconds = match unit {
        "" | "ms" => 0.001,
        "s" => 1.0,
        "m" => 60.0,
        "h" => 3600.0,
        _ => {
            return Err(format!(
                "không hiểu đơn vị \"{unit}\", dùng ms, s, m hoặc h"
            ));
        }
    };
    let number: f64 = number
        .parse()
        .map_err(|_| "cần một con số, ví dụ 500 hoặc 2s".to_owned())?;
    Duration::try_from_secs_f64(number * seconds).map_err(|_| "số quá lớn".to_owned())
}

/// Số trần là byte, 1 KB là 1000 byte, giống cách chương trình in kích thước.
pub fn size(text: &str) -> Result<u64, String> {
    let (number, unit) = split_unit(text);
    let scale = match unit.trim().to_ascii_uppercase().as_str() {
        "" | "B" => 1.0,
        "KB" => 1e3,
        "MB" => 1e6,
        "GB" => 1e9,
        _ => {
            return Err(format!(
                "không hiểu đơn vị \"{unit}\", dùng B, KB, MB hoặc GB"
            ));
        }
    };
    let number: f64 = number
        .parse()
        .map_err(|_| "cần một con số, ví dụ 50MB".to_owned())?;
    Ok((number * scale) as u64)
}

/// Số trần là MB như trong câu báo hết bộ nhớ, và cũng như câu đó, 1 MB ở đây là 1024 × 1024 byte.
pub fn memory(text: &str) -> Result<usize, String> {
    const LEAST: usize = 16;
    let (number, unit) = split_unit(text);
    let scale = match unit.trim().to_ascii_uppercase().as_str() {
        "" | "MB" => 1.0,
        "GB" => 1024.0,
        _ => return Err(format!("không hiểu đơn vị \"{unit}\", dùng MB hoặc GB")),
    };
    let number: f64 = number
        .parse()
        .map_err(|_| "cần một con số, ví dụ 512".to_owned())?;
    let megabytes = (number * scale) as usize;
    if megabytes < LEAST {
        return Err(format!("script cần ít nhất {LEAST} MB"));
    }
    Ok(megabytes.saturating_mul(1024 * 1024))
}

pub fn count(text: &str) -> Result<u32, String> {
    text.parse()
        .map_err(|_| "cần một số nguyên từ 0 trở lên".to_owned())
}

pub fn at_least_one(text: &str) -> Result<u32, String> {
    let count = text.parse().ok().filter(|count| *count > 0);
    count.ok_or_else(|| "cần một số nguyên từ 1 trở lên".to_owned())
}

pub fn pair(text: &str) -> Result<(String, String), String> {
    match text.split_once('=') {
        Some((name, value)) if !name.is_empty() => Ok((name.to_owned(), value.to_owned())),
        _ => Err("cần dạng TÊN=GIÁ TRỊ".to_owned()),
    }
}

pub fn report_target(text: &str) -> Result<(ReporterKind, PathBuf), String> {
    let (kind, path) = pair(text).map_err(|_| "cần dạng KIỂU=FILE".to_owned())?;
    let kind = ReporterKind::from_str(&kind, true)
        .map_err(|_| format!("không có kiểu báo cáo \"{kind}\""))?;
    Ok((kind, path.into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_accept_units() {
        for (text, millis) in [
            ("250", 250),
            ("250ms", 250),
            ("1.5s", 1500),
            ("2m", 120_000),
            ("1h", 3_600_000),
        ] {
            assert_eq!(duration(text), Ok(Duration::from_millis(millis)), "{text}");
        }
        for text in ["", "abc", "5 phút", "1.2.3", "-1", "99999999999999999999h"] {
            assert!(duration(text).is_err(), "{text}");
        }
    }

    #[test]
    fn sizes_accept_units() {
        for (text, bytes) in [
            ("0", 0),
            ("1500", 1500),
            ("64KB", 64_000),
            ("1.5mb", 1_500_000),
            ("2 GB", 2_000_000_000),
            ("10B", 10),
        ] {
            assert_eq!(size(text), Ok(bytes), "{text}");
        }
        for text in ["", "MB", "-1", "5 lít", "1e99GB"] {
            assert!(size(text).is_err(), "{text}");
        }
    }

    #[test]
    fn memory_is_in_megabytes() {
        for (text, megabytes) in [("16", 16), ("512", 512), ("64 mb", 64), ("1.5GB", 1536)] {
            assert_eq!(memory(text), Ok(megabytes * 1024 * 1024), "{text}");
        }
        for text in ["", "0", "15", "-1", "512KB", "abc"] {
            assert!(memory(text).is_err(), "{text}");
        }
    }

    #[test]
    fn a_value_may_contain_equal_signs() {
        assert_eq!(pair("k=v=w"), Ok(("k".to_owned(), "v=w".to_owned())));
        assert_eq!(pair("k="), Ok(("k".to_owned(), String::new())));
        assert!(pair("=v").is_err() && pair("k").is_err());
    }
}
