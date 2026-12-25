use serde_json::{Map, Number, Value};

/// Ghi JSON giống hệt `JSON.stringify`.
///
/// Chữ ký JWT tính trên từng byte này, nên số `1.0` phải thành `1` và khóa dạng số phải đứng
/// trước như JavaScript, thì token mới giống Postman.
pub fn stringify(object: &Map<String, Value>) -> String {
    let mut out = String::new();
    write_object(object, &mut out);
    out
}

fn write_value(value: &Value, out: &mut String) {
    match value {
        Value::Number(number) => out.push_str(&write_number(number)),
        Value::Object(object) => write_object(object, out),
        Value::Array(items) => {
            out.push('[');
            for (at, item) in items.iter().enumerate() {
                if at > 0 {
                    out.push(',');
                }
                write_value(item, out);
            }
            out.push(']');
        }
        Value::Null | Value::Bool(_) | Value::String(_) => out.push_str(&value.to_string()),
    }
}

fn write_object(object: &Map<String, Value>, out: &mut String) {
    let mut entries: Vec<_> = object.iter().collect();
    entries.sort_by_key(|(key, _)| array_index(key).map_or(u64::MAX, u64::from));
    out.push('{');
    for (at, (key, value)) in entries.into_iter().enumerate() {
        if at > 0 {
            out.push(',');
        }
        out.push_str(&Value::from(key.as_str()).to_string());
        out.push(':');
        write_value(value, out);
    }
    out.push('}');
}

/// Khóa mà JavaScript coi là chỉ số mảng và xếp lên đầu theo thứ tự tăng dần.
fn array_index(key: &str) -> Option<u32> {
    let index: u32 = key.parse().ok()?;
    (index != u32::MAX && index.to_string() == key).then_some(index)
}

fn write_number(number: &Number) -> String {
    const EXACT: u64 = 1 << 53;
    match number.as_i64() {
        Some(integer) if integer.unsigned_abs() <= EXACT => integer.to_string(),
        _ => number.as_f64().map_or("null".into(), float),
    }
}

fn float(number: f64) -> String {
    if number == 0.0 {
        return "0".into();
    }
    // `{:e}` cho ra dãy chữ số ngắn nhất đọc lại đúng số cũ, giống quy tắc của JavaScript.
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

    #[test]
    fn matches_output_of_json_stringify_in_node() {
        let input = r#"{"b":1.0,"10":[1e21,1e20,123456789012345680000,1e-7,0.000001,-0.0,-1.5e300],"2":"é\u2028\"\n","a":18446744073709551615,"01":9007199254740993,"-1":0.1,"4294967295":null,"4294967294":true,"x":{"1":{},"0":[]},"y":1.7976931348623157e308,"z":5e-324,"w":100.25}"#;
        let expected = r#"{"2":"é \"\n","10":[1e+21,100000000000000000000,123456789012345680000,1e-7,0.000001,0,-1.5e+300],"4294967294":true,"b":1,"a":18446744073709552000,"01":9007199254740992,"-1":0.1,"4294967295":null,"x":{"0":[],"1":{}},"y":1.7976931348623157e+308,"z":5e-324,"w":100.25}"#;
        assert_eq!(stringify(&serde_json::from_str(input).unwrap()), expected);
    }
}
