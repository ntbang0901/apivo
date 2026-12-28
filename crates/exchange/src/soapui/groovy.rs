//! A few common Groovy `${=…}` expressions. Only the exact forms are accepted, the rest stay so their meaning is
//! not changed by mistake.

pub mod step;

pub enum Value {
    /// Text that replaces the original spot.
    Text(String),
    /// A JavaScript expression, computed before each send.
    Script(String),
}

pub fn translate(code: &str, case_name: &str) -> Option<Value> {
    let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    match code.as_str() {
        "java.util.UUID.randomUUID()" | "UUID.randomUUID()" => {
            return Some(Value::Text("{{$randomUUID}}".into()));
        }
        "testCase.name" | "testRunner.testCase.name" if !case_name.is_empty() => {
            return Some(Value::Text(case_name.to_owned()));
        }
        "System.currentTimeMillis()" => return Some(Value::Script("Date.now()".into())),
        _ => {}
    }
    if let Some(range) = between(&code, "String.valueOf(Math.random()).substring(", ")") {
        let (from, to) = range.split_once(',')?;
        let (from, to): (u8, u8) = (from.parse().ok()?, to.parse().ok()?);
        return Some(Value::Script(format!(
            "String(Math.random()).substring({from}, {to})"
        )));
    }
    let most = between(&code, "(Math.random()*", ").toInteger()")
        .or_else(|| between(&code, "(int)(Math.random()*", ")"))?;
    let most: u64 = most.parse().ok()?;
    Some(Value::Script(format!("Math.floor(Math.random() * {most})")))
}

fn between<'a>(code: &'a str, start: &str, end: &str) -> Option<&'a str> {
    code.strip_prefix(start)?.strip_suffix(end)
}
