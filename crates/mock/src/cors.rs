//! Headers that let web pages of another origin call the mock.

use crate::answer::Incoming;

pub(crate) fn is_preflight(call: &Incoming) -> bool {
    call.method.eq_ignore_ascii_case("OPTIONS")
        && call.header("origin").is_some()
        && call.header("access-control-request-method").is_some()
}

/// Headers the mock writes itself when CORS is on.
pub(crate) fn is_own(name: &str) -> bool {
    name.to_ascii_lowercase().starts_with("access-control-")
}

/// Echoes exactly what the browser asked for, so that calls with cookies are allowed too.
///
/// `answered` holds the header names of the answer: for a call with cookies the browser reads `*` as a header
/// named `*`, so every name has to be listed.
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
