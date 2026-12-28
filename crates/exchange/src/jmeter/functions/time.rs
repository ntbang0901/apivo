//! Java date patterns (`SimpleDateFormat`) into moment patterns.

/// Pattern names JMeter predefines in `jmeter.properties`.
fn named(format: &str) -> &str {
    match format {
        "YMD" => "yyyyMMdd",
        "HMS" => "HHmmss",
        "YMDHMS" => "yyyyMMdd-HHmmss",
        format => format,
    }
}

/// A Java letter repeated `count` times. `None` when moment writes it the same.
fn token(letter: char, count: usize) -> Option<String> {
    Some(match (letter, count) {
        ('y' | 'Y', 2) => "YY".into(),
        ('y' | 'Y', _) => "YYYY".into(),
        ('d', _) => "D".repeat(count),
        ('D', 3) => "DDDD".into(),
        ('D', _) => "DDD".into(),
        ('E', ..=3) => "ddd".into(),
        ('E', _) => "dddd".into(),
        ('u', _) => "E".into(),
        ('a', _) => "A".into(),
        ('Z', _) | ('X', 2) => "ZZ".into(),
        ('z' | 'X', _) => "Z".into(),
        _ => return None,
    })
}

pub fn moment(java: &str) -> String {
    let mut out = String::new();
    let mut letters = named(java).chars().peekable();
    while let Some(letter) = letters.next() {
        if letter == '\'' {
            // Two adjacent quotes are one quote, inside or outside literal text.
            let mut text = String::new();
            while let Some(next) = letters.next() {
                if next != '\'' {
                    text.push(next);
                } else if text.is_empty() || letters.next_if_eq(&'\'').is_none() {
                    break;
                } else {
                    text.push(next);
                }
            }
            out += &match text.as_str() {
                "" => "'".to_owned(),
                text => format!("[{text}]"),
            };
            continue;
        }
        let mut count = 1;
        while letters.next_if_eq(&letter).is_some() {
            count += 1;
        }
        out += &token(letter, count).unwrap_or_else(|| letter.to_string().repeat(count));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::moment;

    #[test]
    fn java_patterns_become_moment_patterns() {
        for (java, expected) in [
            (
                "yyyy-MM-dd'T'HH:mm:ss.SSS'Z'",
                "YYYY-MM-DD[T]HH:mm:ss.SSS[Z]",
            ),
            ("EEE, d MMM yy hh:mm a", "ddd, D MMM YY hh:mm A"),
            ("HH 'o''clock' XXX", "HH [o'clock] Z"),
            ("YMDHMS", "YYYYMMDD-HHmmss"),
        ] {
            assert_eq!(moment(java), expected, "{java}");
        }
    }
}
