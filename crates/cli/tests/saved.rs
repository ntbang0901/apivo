//! Running a collection in a workspace lets `$response` and `loginRequest` reach requests in other collections.

mod support;

use std::fs;

use s1post_testkit::Reply;
use serde_json::json;
use support::Place;

/// "Đơn hàng" takes its token from "Đăng nhập" in collection "Tài khoản", and that request asks a question.
fn workspace() -> Place {
    let place = Place::new();
    place
        .server
        .reply("/vao", Reply::json(&json!({ "token": "bi-mat-rat-dai-9" })));
    let put = |name: &str, text: &str| {
        let path = place.path(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    put("s1post.yaml", "s1post: 1\nid: w1\nname: Cửa hàng\n");
    put(
        "collections/tai-khoan/collection.yaml",
        "id: c1\nname: Tài khoản\n",
    );
    put(
        "collections/tai-khoan/dang-nhap.yaml",
        "id: r1\nname: Đăng nhập\norder: 1\nmethod: GET\nurl: '{{base}}/vao'\nheaders:\n  - name: X-Ma\n    value: '{{?Mã OTP}}'\n",
    );
    put(
        "collections/don-hang/collection.yaml",
        "id: c2\nname: Đơn hàng\n",
    );
    put(
        "collections/don-hang/xem.yaml",
        "id: r2\nname: Xem\norder: 1\nmethod: GET\nurl: '{{base}}/xem'\nheaders:\n  - name: X-Token\n    value: \"{{$response('Đăng nhập', '$.token', 'auto')}}\"\n",
    );
    put(
        "collections/don-hang/sua.yaml",
        "id: r3\nname: Sửa\norder: 2\nmethod: GET\nurl: '{{base}}/sua'\nauth:\n  type: loginRequest\n  request: r1\n  path: $.token\n",
    );
    put(
        "environments/goc.yaml",
        &format!(
            "id: e0\nname: Gốc\nvariables:\n  - name: base\n    value: '{}'\n",
            place.server.url("")
        ),
    );
    place
}

const RUN: [&str; 4] = ["run", "collections/don-hang", "-e", "environments/goc.yaml"];

#[test]
fn a_request_of_another_collection_is_sent_along_as_in_the_app() {
    let place = workspace();
    let args = [&RUN[..], &["--answer", "Mã OTP=123456"]].concat();
    let ran = place.s1post(&args).exits(0);
    let requests = place.server.requests();
    let logins = requests.iter().filter(|one| one.target() == "/vao");
    let answered: Vec<_> = logins.map(|one| one.header("X-Ma")).collect();
    assert!(!answered.is_empty() && answered.iter().all(|one| *one == Some("123456")));
    let sent = |path: &str| requests.iter().find(|one| one.target() == path).unwrap();
    assert_eq!(sent("/xem").header("X-Token"), Some("bi-mat-rat-dai-9"));
    assert_eq!(
        sent("/sua").header("Authorization"),
        Some("Bearer bi-mat-rat-dai-9")
    );
    assert!(ran.out.contains("Đăng nhập"), "{}", ran.out);
    assert!(!ran.out.contains("bi-mat-rat-dai-9"), "{}", ran.out);
}

#[test]
fn the_questions_of_another_collection_are_asked_before_anything_is_sent() {
    let place = workspace();
    let ran = place.s1post(&RUN).exits(2);
    assert!(ran.err.contains("unanswered: Mã OTP"), "{}", ran.err);
    assert!(place.server.requests().is_empty());
}

/// The environment beats collection variables, and a disabled header goes nowhere.
#[test]
fn only_a_login_that_will_really_be_sent_is_asked_about() {
    let place = workspace();
    let put = |name: &str, text: &str| fs::write(place.path(name), text).unwrap();
    let look = |header: &str| {
        format!(
            "id: r2\nname: Xem\norder: 1\nmethod: GET\nurl: '{{{{base}}}}/xem'\nheaders:\n  - name: X-Token\n{header}"
        )
    };
    let args = [&RUN[..], &["-i", "Xem"]].concat();
    let token = "\"{{$response('Đăng nhập', '$.token', 'auto')}}\"";
    let off = look(&format!("    value: {token}\n    enabled: false\n"));
    put("collections/don-hang/xem.yaml", &off);
    place.s1post(&args).exits(0);
    assert_eq!(place.server.trail(), "/xem");

    let through = look("    value: '{{token}}'\n");
    put("collections/don-hang/xem.yaml", &through);
    let own = "id: c2\nname: Đơn hàng\nvariables:\n  - name: token\n    value: tạm\n";
    put("collections/don-hang/collection.yaml", own);
    let base = place.server.url("");
    let environment = format!(
        "id: e0\nname: Gốc\nvariables:\n  - name: base\n    value: '{base}'\n  - name: token\n    value: {token}\n"
    );
    put("environments/goc.yaml", &environment);
    let ran = place.s1post(&args).exits(2);
    assert!(ran.err.contains("unanswered: Mã OTP"), "{}", ran.err);
    assert_eq!(place.server.trail(), "/xem");
}
