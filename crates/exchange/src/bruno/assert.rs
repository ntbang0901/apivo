//! Khối `assert` của Bruno (`biểu thức toán tử giá trị`) thành một test `pm.test`.

use s1post_store::Scripts;
use serde_json::Value;

use crate::{
    Bundle,
    foreign::{field_of, quote},
    script::{Dialect, translate_expression, with_helpers},
};

pub(super) fn add(assertions: &[Value], at: &str, scripts: &mut Scripts, bundle: &mut Bundle) {
    let mut tests = vec![];
    for one in assertions {
        if one["disabled"] == Value::Bool(true) {
            continue;
        }
        let expression = field_of(one, "expression");
        let operator = field_of(one, "operator");
        let value = field_of(one, "value");
        let read = translate_expression(&expression, Dialect::Bruno);
        let Some(check) = check(&read.code, &operator, &value).filter(|_| read.left.is_empty())
        else {
            bundle.note(
                at,
                format!("chưa chuyển được dòng assert `{expression}: {operator} {value}`"),
            );
            continue;
        };
        let name = format!("{expression} {operator} {value}");
        tests.push(format!(
            "pm.test({}, () => {check});",
            quote(name.trim_end())
        ));
    }
    if tests.is_empty() {
        return;
    }
    let tests = with_helpers(&scripts.after_response, tests.join("\n"));
    if !scripts.after_response.is_empty() {
        scripts.after_response.push_str("\n\n");
    }
    scripts.after_response.push_str(&tests);
}

/// Chữ trong file thành giá trị JavaScript.
fn literal(value: &str) -> String {
    let value = value.trim();
    if value.contains("{{") {
        return format!("pm.variables.replaceIn({})", quote(value));
    }
    let is_json = matches!(value, "true" | "false" | "null")
        || value.parse::<f64>().is_ok_and(f64::is_finite);
    let quoted = value.len() > 1
        && ['"', '\'']
            .iter()
            .any(|mark| value.starts_with(*mark) && value.ends_with(*mark));
    match (is_json, quoted) {
        (true, _) => value.to_owned(),
        (_, true) => quote(&value[1..value.len() - 1]),
        _ => quote(value),
    }
}

fn check(actual: &str, operator: &str, value: &str) -> Option<String> {
    let expect = |rest: String| Some(format!("pm.expect({actual}).{rest}"));
    let list = || {
        let items: Vec<String> = value.split(',').map(literal).collect();
        items.join(", ")
    };
    let text = literal(value);
    let holds = |method: &str| {
        Some(format!(
            "pm.expect(String({actual}).{method}({text})).to.be.true"
        ))
    };
    let pattern = || match value
        .strip_prefix('/')
        .and_then(|rest| rest.rsplit_once('/'))
    {
        Some((pattern, flags)) => format!("new RegExp({}, {})", quote(pattern), quote(flags)),
        None => format!("new RegExp({text})"),
    };
    match operator {
        "eq" | "equals" => expect(format!("to.eql({text})")),
        "neq" | "notEquals" => expect(format!("to.not.eql({text})")),
        "gt" => expect(format!("to.be.above({text})")),
        "gte" => expect(format!("to.be.at.least({text})")),
        "lt" => expect(format!("to.be.below({text})")),
        "lte" => expect(format!("to.be.at.most({text})")),
        "in" => expect(format!("to.be.oneOf([{}])", list())),
        "notIn" => expect(format!("to.not.be.oneOf([{}])", list())),
        "between" => expect(format!("to.be.within({})", list())),
        "contains" => expect(format!("to.include({text})")),
        "notContains" => expect(format!("to.not.include({text})")),
        "length" => expect(format!("to.have.lengthOf({text})")),
        "matches" => expect(format!("to.match({})", pattern())),
        "notMatches" => expect(format!("to.not.match({})", pattern())),
        "startsWith" => holds("startsWith"),
        "endsWith" => holds("endsWith"),
        "isEmpty" => expect("to.be.empty".into()),
        "isNotEmpty" => expect("to.not.be.empty".into()),
        "isNull" => expect("to.be.null".into()),
        "isUndefined" => expect("to.be.undefined".into()),
        "isDefined" => expect("to.not.be.undefined".into()),
        "isTruthy" => expect("to.be.ok".into()),
        "isFalsy" => expect("to.not.be.ok".into()),
        "isJson" => expect("to.be.an('object')".into()),
        "isNumber" => expect("to.be.a('number')".into()),
        "isString" => expect("to.be.a('string')".into()),
        "isBoolean" => expect("to.be.a('boolean')".into()),
        "isArray" => expect("to.be.an('array')".into()),
        _ => None,
    }
}
