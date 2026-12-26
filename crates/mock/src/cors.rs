//! Header để trang web ở nguồn khác gọi được mock.

use crate::answer::Incoming;

pub(crate) fn is_preflight(call: &Incoming) -> bool {
    call.method.eq_ignore_ascii_case("OPTIONS")
        && call.header("origin").is_some()
        && call.header("access-control-request-method").is_some()
}

/// Trả lại đúng những gì trình duyệt hỏi, để cả lời gọi kèm cookie cũng được phép.
pub(crate) fn headers(call: &Incoming) -> Vec<(String, String)> {
    let mut list = vec![];
    let mut add = |name: &str, value: &str| list.push((name.to_owned(), value.to_owned()));
    match call.header("origin") {
        Some(origin) => {
            add("Access-Control-Allow-Origin", origin);
            add("Access-Control-Allow-Credentials", "true");
            add("Vary", "Origin");
        }
        None => add("Access-Control-Allow-Origin", "*"),
    }
    add("Access-Control-Expose-Headers", "*");
    if call.method.eq_ignore_ascii_case("OPTIONS") {
        let method = call.header("access-control-request-method");
        add(
            "Access-Control-Allow-Methods",
            method.unwrap_or("GET, HEAD, POST, PUT, PATCH, DELETE, OPTIONS"),
        );
        let wanted = call.header("access-control-request-headers");
        add("Access-Control-Allow-Headers", wanted.unwrap_or("*"));
        add("Access-Control-Allow-Private-Network", "true");
    }
    list
}
