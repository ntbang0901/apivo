use serde_json::Value;

/// Đi tới tận chỗ khác nhau nhỏ nhất, để không phải tự dò trong hai khối JSON dài.
pub fn compare(path: &str, postman: &Value, ours: &Value, found: &mut Vec<String>) {
    match (postman, ours) {
        (Value::Array(theirs), Value::Array(mine)) if theirs.len() == mine.len() => {
            for (at, (theirs, mine)) in theirs.iter().zip(mine).enumerate() {
                compare(&format!("{path}[{at}]"), theirs, mine, found);
            }
        }
        (Value::Object(theirs), Value::Object(mine))
            if theirs.len() == mine.len() && theirs.keys().all(|key| mine.contains_key(key)) =>
        {
            for (key, value) in theirs {
                compare(&format!("{path}.{key}"), value, &mine[key], found);
            }
        }
        _ if postman != ours => {
            found.push(format!("{path}\n  Postman: {postman}\n  ta:      {ours}"));
        }
        _ => {}
    }
}
