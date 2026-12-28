//! Bruno's `assert` block (`expression operator value`) turned into a `pm.test` test.

use s1post_store::Scripts;
use serde_json::Value;

use crate::{
    Bundle,
    foreign::{field_of, quote},
    script::{Dialect, check, translate_expression, with_helpers},
};

/// Operators Bruno understands. A line not starting with one of them means equality.
const OPERATORS: [&str; 30] = [
    "eq",
    "neq",
    "equals",
    "notEquals",
    "gt",
    "gte",
    "lt",
    "lte",
    "in",
    "notIn",
    "contains",
    "notContains",
    "length",
    "matches",
    "notMatches",
    "startsWith",
    "endsWith",
    "between",
    "isEmpty",
    "isNotEmpty",
    "isNull",
    "isUndefined",
    "isDefined",
    "isTruthy",
    "isFalsy",
    "isJson",
    "isNumber",
    "isString",
    "isBoolean",
    "isArray",
];

/// `eq 200` into operator and value; a bare `200` means `eq 200`.
pub(super) fn split(written: &str) -> (&str, &str) {
    let written = written.trim();
    let (first, rest) = written
        .split_once(char::is_whitespace)
        .unwrap_or((written, ""));
    match OPERATORS.contains(&first) {
        true => (first, rest.trim()),
        false => ("eq", written),
    }
}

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
                format!("could not convert the assert line `{expression}: {operator} {value}`"),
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
