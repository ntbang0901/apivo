//! "Chạy request khác trước khi gửi" thành `pm.execution.runRequest` đặt đầu script trước khi gửi.

use std::collections::HashMap;

use serde_json::Value;

use crate::{
    Bundle,
    foreign::{field_of, list_of, quote},
};

/// ID trong file của Thunder Client và ID mới của request tương ứng.
pub(super) type Ids = HashMap<String, String>;

/// `is_shared` là của folder hay collection: script đó chạy cả cho chính request được gọi.
pub(super) fn lines(
    pre: &Value,
    ids: &Ids,
    is_shared: bool,
    at: &str,
    bundle: &mut Bundle,
) -> Vec<String> {
    let mut targets = vec![];
    let mut calls = vec![];
    for one in list_of(pre, "runRequests") {
        let Some(id) = ids.get(&field_of(one, "reqId")) else {
            bundle.note(
                at,
                "request được chạy trước khi gửi không nằm trong collection này nên chưa nối được, \
                 hãy thêm pm.execution.runRequest bằng tay",
            );
            continue;
        };
        targets.push(quote(id));
        let call = format!("await pm.execution.runRequest({});", quote(id));
        calls.push(match field_of(one, "triggerCondition").as_str() {
            "" | "run-always" => call,
            "run-var-empty" => {
                let value = field_of(one, "triggerValue");
                let name = value.trim().trim_start_matches("{{").trim_end_matches("}}");
                match name {
                    "" => call,
                    name => format!("if (!pm.variables.get({})) {call}", quote(name)),
                }
            }
            other => {
                bundle.note(
                    at,
                    format!(
                        "điều kiện `{other}` chưa chuyển được nên request chạy trước sẽ được gửi \
                         mỗi lần, hãy sửa trong script trước khi gửi"
                    ),
                );
                call
            }
        });
    }
    if is_shared && !calls.is_empty() {
        let guard = format!(
            "if (![{}].includes(pm.info.requestId)) {{",
            targets.join(", ")
        );
        calls = std::iter::once(guard)
            .chain(calls.into_iter().map(|call| format!("  {call}")))
            .chain(["}".to_owned()])
            .collect();
    }
    calls
}
