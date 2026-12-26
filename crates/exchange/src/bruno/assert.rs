//! Khối `assert` của Bruno (`biểu thức toán tử giá trị`) thành một test `pm.test`.

use s1post_store::Scripts;
use serde_json::Value;

use crate::{
    Bundle,
    foreign::{field_of, quote},
    script::{Dialect, check, translate_expression, with_helpers},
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
