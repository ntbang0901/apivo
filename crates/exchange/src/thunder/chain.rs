//! "Run another request before sending" into `pm.execution.runRequest` at the top of the pre-request script.

use std::collections::HashMap;

use serde_json::Value;

use crate::{
    Bundle,
    foreign::{field_of, list_of, quote},
};

/// ID in the Thunder Client file and the new ID of the matching request.
pub(super) type Ids = HashMap<String, String>;

/// `is_shared` means it belongs to a folder or collection: that script also runs for the called request itself.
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
                "the request to run before sending is not in this collection, so it was not \
                 linked; add pm.execution.runRequest by hand",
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
                        "condition `{other}` could not be converted, so the pre-run request is sent \
                        every time; adjust the pre-request script"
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
