//! The `Cookie` header must be identical to `postman-runtime` 7.57.0. Expected results come from running it.

mod common;

use common::{NOW, url};
use s1post_cookies::Jar;
use serde::Deserialize;

#[derive(Deserialize)]
struct Case {
    name: String,
    set: Set,
    get: Get,
    cookie: Option<String>,
}

#[derive(Deserialize)]
struct Set {
    host: String,
    path: String,
    headers: Vec<String>,
}

#[derive(Deserialize)]
struct Get {
    host: String,
    path: String,
}

#[test]
fn cookie_header_matches_postman_runtime() {
    let cases: Vec<Case> =
        serde_json::from_str(include_str!("fixtures/postman-runtime.json")).unwrap();
    assert!(cases.len() > 90);
    let mut wrong = Vec::new();
    for case in cases {
        let jar = Jar::new();
        let from = url(&format!("http://{}{}", case.set.host, case.set.path));
        for header in &case.set.headers {
            let _ = jar.set_at(&from, header, NOW);
        }
        let to = url(&format!("http://{}{}", case.get.host, case.get.path));
        let got = jar.header_for_at(&to, NOW);
        if got != case.cookie {
            wrong.push(format!(
                "{}: {got:?}, Postman: {:?}",
                case.name, case.cookie
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
