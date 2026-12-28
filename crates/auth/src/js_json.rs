use s1post_core::number_to_js;
use serde_json::{Map, Value};

/// Writes JSON exactly like `JSON.stringify`.
///
/// The JWT signature is over these bytes, so `1.0` has to become `1` and numeric keys have to come first as in
/// JavaScript for the token to match.
pub fn stringify(object: &Map<String, Value>) -> String {
    let mut out = String::new();
    write_object(object, &mut out);
    out
}

fn write_value(value: &Value, out: &mut String) {
    match value {
        Value::Number(number) => out.push_str(&number_to_js(number)),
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

/// Keys JavaScript treats as array indexes and puts first in ascending order.
fn array_index(key: &str) -> Option<u32> {
    let index: u32 = key.parse().ok()?;
    (index != u32::MAX && index.to_string() == key).then_some(index)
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
