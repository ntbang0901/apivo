//! Simple JavaScript in JSR223 or BeanShell into `pm`. Code touching Java is not
//! translated.

/// Only these calls are rewritten; with any other JMeter object left, the whole snippet is dropped.
const REPLACED: [(&str, &str); 6] = [
    ("prev.getResponseDataAsString()", "pm.response.text()"),
    ("prev.getResponseCode()", "String(pm.response.code)"),
    ("log.info(", "console.log("),
    ("log.warn(", "console.warn("),
    ("log.error(", "console.error("),
    ("log.debug(", "console.debug("),
];
const UNKNOWN: [&str; 16] = [
    "prev.",
    "ctx.",
    "sampler.",
    "props.",
    "SampleResult",
    "vars.",
    "java.",
    "Java.",
    "javax.",
    "org.",
    "Packages",
    "importPackage",
    "import ",
    "Parameters",
    "args[",
    "AssertionResult",
];

/// `None` when the code does something `pm` cannot. `after` means it runs once the response is in.
pub fn translate(code: &str, after: bool) -> Option<String> {
    let mut code = code.to_owned();
    if !after && (code.contains("prev.")) {
        return None;
    }
    for (old, new) in REPLACED {
        code = code.replace(old, new);
    }
    code = replace_calls(&code, "vars.get(", |arguments| {
        Some(format!("pm.variables.get({arguments})"))
    })?;
    code = replace_calls(&code, "vars.put(", |arguments| {
        Some(format!("pm.collectionVariables.set({arguments})"))
    })?;
    let is_unknown = UNKNOWN.iter().any(|name| code.contains(name));
    (!is_unknown).then(|| code.trim().to_owned())
}

/// Rewrite each `name(…)` call, finding the matching parenthesis.
fn replace_calls(code: &str, name: &str, write: impl Fn(&str) -> Option<String>) -> Option<String> {
    let mut out = String::new();
    let mut rest = code;
    while let Some(start) = rest.find(name) {
        let inside = &rest[start + name.len()..];
        let end = closing(inside)?;
        out.push_str(&rest[..start]);
        out.push_str(&write(&inside[..end])?);
        rest = &inside[end + 1..];
    }
    out.push_str(rest);
    Some(out)
}

fn closing(text: &str) -> Option<usize> {
    let mut depth = 0;
    let mut quote = None;
    let mut escaped = false;
    for (at, letter) in text.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match (quote, letter) {
            (Some(_), '\\') => escaped = true,
            (Some(open), letter) if letter == open => quote = None,
            (Some(_), _) => {}
            (None, '\'' | '"' | '`') => quote = Some(letter),
            (None, '(') => depth += 1,
            (None, ')') if depth == 0 => return Some(at),
            (None, ')') => depth -= 1,
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_scripts_become_pm_scripts() {
        assert_eq!(
            translate(
                "var a = JSON.parse(prev.getResponseDataAsString());\nvars.put('id', String(a.id));\nlog.info(vars.get(\"x)\"));",
                true
            )
            .unwrap(),
            "var a = JSON.parse(pm.response.text());\npm.collectionVariables.set('id', String(a.id));\nconsole.log(pm.variables.get(\"x)\"));"
        );
        for code in [
            "ctx.getThreadNum()",
            "vars.putObject('a', 1)",
            "new java.util.Date()",
            "prev.setSuccessful(false)",
            "vars.put('a'",
        ] {
            assert_eq!(translate(code, true), None, "{code}");
        }
        assert_eq!(translate("prev.getResponseCode()", false), None);
    }
}
