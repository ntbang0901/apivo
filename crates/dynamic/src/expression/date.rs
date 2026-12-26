use chrono::{DateTime, FixedOffset, Local, NaiveDate, NaiveDateTime, Offset, TimeZone, Utc};

/// Số từ mức này trở lên là mili giây; tính bằng giây thì đã là năm 5138.
const MILLIS_FROM: i64 = 100_000_000_000;

/// Các mẫu theo cách viết của moment, dài đứng trước để `MM` không bị đọc thành hai `M`.
const TOKENS: &[(&str, &str)] = &[
    ("YYYY", "%Y"),
    ("SSS", "%3f"),
    ("YY", "%y"),
    ("MM", "%m"),
    ("DD", "%d"),
    ("HH", "%H"),
    ("hh", "%I"),
    ("mm", "%M"),
    ("ss", "%S"),
    ("ZZ", "%z"),
    ("M", "%-m"),
    ("D", "%-d"),
    ("H", "%-H"),
    ("h", "%-I"),
    ("m", "%-M"),
    ("s", "%-S"),
    ("A", "%p"),
    ("a", "%P"),
    ("Z", "%:z"),
    ("X", "%s"),
];

/// `zone` là `UTC`, một độ lệch như `+07:00`, hoặc trống cho giờ của máy này.
pub(super) fn format(text: &str, pattern: &str, zone: &str) -> Result<String, String> {
    let time = read(text.trim()).ok_or_else(|| {
        "giá trị không phải một thời điểm. Dùng số giây, số mili giây hoặc dạng 2026-01-31T08:00:00Z"
            .to_owned()
    })?;
    let offset = match zone.trim() {
        "" => Local.offset_from_utc_datetime(&time.naive_utc()).fix(),
        "UTC" | "utc" | "Z" => Utc.fix(),
        zone => zone
            .parse::<FixedOffset>()
            .map_err(|_| format!("không hiểu múi giờ {zone}, dùng UTC hoặc +07:00"))?,
    };
    Ok(write(time.with_timezone(&offset), pattern))
}

fn read(text: &str) -> Option<DateTime<Utc>> {
    if let Ok(number) = text.parse::<i64>() {
        return if number.abs() >= MILLIS_FROM {
            DateTime::from_timestamp_millis(number)
        } else {
            DateTime::from_timestamp(number, 0)
        };
    }
    if let Ok(time) = DateTime::parse_from_rfc3339(text) {
        return Some(time.to_utc());
    }
    let local = |time: NaiveDateTime| Some(Local.from_local_datetime(&time).earliest()?.to_utc());
    if let Ok(time) = text.replacen(' ', "T", 1).parse::<NaiveDateTime>() {
        return local(time);
    }
    text.parse::<NaiveDate>()
        .ok()
        .and_then(|date| local(date.and_hms_opt(0, 0, 0)?))
}

fn write(time: DateTime<FixedOffset>, pattern: &str) -> String {
    let mut out = String::new();
    let mut rest = pattern;
    while let Some(letter) = rest.chars().next() {
        if let Some((plain, after)) = rest.strip_prefix('[').and_then(|text| text.split_once(']')) {
            out.push_str(plain);
            rest = after;
        } else if let Some((token, code)) = TOKENS.iter().find(|(token, _)| rest.starts_with(token))
        {
            out.push_str(&time.format(code).to_string());
            rest = &rest[token.len()..];
        } else if let Some(after) = rest.strip_prefix('x') {
            out.push_str(&time.timestamp_millis().to_string());
            rest = after;
        } else {
            out.push(letter);
            rest = &rest[letter.len_utf8()..];
        }
    }
    out
}
