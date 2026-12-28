use serde_json::Value;

/// Descends to the smallest difference, so nobody has to search two long JSON blocks.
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
