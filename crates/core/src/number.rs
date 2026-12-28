use std::io::{self, Write};

use serde::Serialize;
use serde_json::{
    Number, Value,
    ser::{Formatter, Serializer},
};

/// Numbers written the way JavaScript writes them, so requests match what other API tools send.
/// Integers keep every digit: JavaScript rounds from 2^53, which corrupts long ids.
pub(crate) fn number_to_text(number: &Number) -> String {
    match number.as_f64() {
        Some(value) if number.is_f64() => float(value),
        _ => number.to_string(),
    }
}

/// Exactly what `JSON.stringify` writes, including integers rounded from 2^53.
pub fn number_to_js(number: &Number) -> String {
    const EXACT: u64 = 1 << 53;
    match number.as_i64() {
        Some(integer) if integer.unsigned_abs() <= EXACT => integer.to_string(),
        _ => number.as_f64().map_or("null".into(), float),
    }
}

/// JSON with numbers written as [`number_to_text`] does.
pub(crate) fn json_text(value: &Value) -> String {
    let mut out = vec![];
    let mut writer = Serializer::with_formatter(&mut out, JsNumbers);
    match value.serialize(&mut writer) {
        Ok(()) => String::from_utf8_lossy(&out).into_owned(),
        Err(_) => value.to_string(),
    }
}

struct JsNumbers;

impl Formatter for JsNumbers {
    fn write_f64<W: ?Sized + Write>(&mut self, writer: &mut W, value: f64) -> io::Result<()> {
        writer.write_all(float(value).as_bytes())
    }
}

fn float(number: f64) -> String {
    if number == 0.0 {
        return "0".into();
    }
    // `{:e}` gives the shortest digits that read back as the same number, the rule JavaScript uses.
    let text = format!("{:e}", number.abs());
    let (digits, exponent) = text.split_once('e').unwrap_or((&text, "0"));
    let digits = digits.replace('.', "");
    let (count, point) = (
        digits.len() as i32,
        exponent.parse::<i32>().unwrap_or(0) + 1,
    );
    let zeros = |count: i32| "0".repeat(count as usize);
    let shown = if count <= point && point <= 21 {
        format!("{digits}{}", zeros(point - count))
    } else if 0 < point && point <= 21 {
        format!(
            "{}.{}",
            &digits[..point as usize],
            &digits[point as usize..]
        )
    } else if -6 < point && point <= 0 {
        format!("0.{}{digits}", zeros(-point))
    } else {
        let (first, rest) = digits.split_at(1);
        let dot = if rest.is_empty() { "" } else { "." };
        format!("{first}{dot}{rest}e{:+}", point - 1)
    };
    if number < 0.0 {
        format!("-{shown}")
    } else {
        shown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn number(text: &str) -> Number {
        serde_json::from_str(text).unwrap()
    }

    /// The second column is what Node prints for `String(JSON.parse(…))`.
    #[test]
    fn floats_match_node() {
        for (input, expected) in [
            ("1.0", "1"),
            ("0.0000015", "0.0000015"),
            ("0.000001", "0.000001"),
            ("1e-7", "1e-7"),
            ("-2.5e-7", "-2.5e-7"),
            ("1e20", "100000000000000000000"),
            ("1e21", "1e+21"),
            ("-1.5e300", "-1.5e+300"),
            ("1.7976931348623157e308", "1.7976931348623157e+308"),
            ("5e-324", "5e-324"),
            ("100.25", "100.25"),
            ("-0.0", "0"),
            ("123456789012345680000", "123456789012345680000"),
        ] {
            assert_eq!(number_to_text(&number(input)), expected);
            assert_eq!(number_to_js(&number(input)), expected);
        }
    }

    #[test]
    fn long_integers_are_rounded_only_when_matching_node() {
        for (input, node) in [
            ("9007199254740992", "9007199254740992"),
            ("9007199254740993", "9007199254740992"),
            ("18446744073709551615", "18446744073709552000"),
            ("-9223372036854775808", "-9223372036854776000"),
        ] {
            assert_eq!(number_to_text(&number(input)), input);
            assert_eq!(number_to_js(&number(input)), node);
        }
    }
}
