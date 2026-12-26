//! Header để trang web ở nguồn khác gọi được mock.

use crate::answer::Incoming;

pub(crate) fn is_preflight(call: &Incoming) -> bool {
    call.method.eq_ignore_ascii_case("OPTIONS")
        && call.header("origin").is_some()
        && call.header("access-control-request-method").is_some()
}

/// Header mock tự viết khi bật CORS.
pub(crate) fn is_own(name: &str) -> bool {
    name.to_ascii_lowercase().starts_with("access-control-")
}

/// Trả lại đúng những gì trình duyệt hỏi, để cả lời gọi kèm cookie cũng được phép.
///
/// `answered` là tên các header của câu trả lời: với lời gọi kèm cookie, trình duyệt hiểu `*` là một
/// header tên `*`, nên phải kể từng tên.
pub(crate) fn headers<'a>(
    call: &Incoming,
    answered: impl Iterator<Item = &'a str>,
) -> Vec<(String, String)> {
    let mut list = vec![];
    let mut add = |name: &str, value: &str| list.push((name.to_owned(), value.to_owned()));
    match call.header("origin") {
        Some(origin) => {
            add("Access-Control-Allow-Origin", origin);
            add("Access-Control-Allow-Credentials", "true");
            add("Vary", "Origin");
            let names: Vec<&str> = answered.collect();
            add("Access-Control-Expose-Headers", &names.join(", "));
        }
        None => {
            add("Access-Control-Allow-Origin", "*");
            add("Access-Control-Expose-Headers", "*");
        }
    }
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
