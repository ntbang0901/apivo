//! Bí mật không được lọt ra màn hình hay báo cáo, dù script vừa đặt, server vừa trả hay viết thẳng
//! trong collection.

mod support;

use serde_json::{Value, json};
use support::{PASS, Place, Ran, get};

const REPORTS: [&str; 5] = ["r.json", "r.xml", "r.html", "r.har", "r.ndjson"];

/// Chạy `c.json` với mọi báo cáo.
fn run(place: &Place, more: &[&str]) -> Ran {
    let kinds = [
        "json=r.json",
        "junit=r.xml",
        "html=r.html",
        "har=r.har",
        "ndjson=r.ndjson",
    ];
    let reports = kinds.iter().flat_map(|kind| ["--report", kind]);
    let args: Vec<_> = ["run", "c.json", "--verbose"]
        .into_iter()
        .chain(reports)
        .chain(more.iter().copied())
        .collect();
    place.s1post(&args)
}

/// Không nơi nào còn chữ này, viết thẳng, thành mảng số hay base64.
fn assert_hidden(place: &Place, ran: &Ran, secrets: &[&str]) {
    let shown = [("màn hình", ran.out.clone() + &ran.err)];
    let files = REPORTS.map(|name| (name, place.read(name)));
    for (name, text) in shown.iter().chain(&files) {
        for secret in secrets {
            let bytes: Vec<_> = secret.bytes().map(|byte| byte.to_string()).collect();
            for form in [(*secret).to_owned(), bytes.join(",")] {
                assert!(!text.contains(&form), "{name} còn {form}: {text}");
            }
        }
    }
}

fn before(source: &str) -> Value {
    json!({"listen": "prerequest", "script": {"exec": source}})
}

#[test]
fn a_value_is_hidden_from_the_moment_a_script_sets_it() {
    let place = Place::new();
    let mut set = get(
        "A",
        "/a/{{password}}/{{token}}/{{pin}}",
        "pm.environment.set('password', 'mới-1'); pm.environment.unset('password');",
    );
    set["event"].as_array_mut().unwrap().push(before(
        "pm.environment.set('password', 'cũ-1'); console.log('vừa đặt', pm.environment.get('password'));
         pm.variables.set('token', 'cục-bộ-1'); pm.environment.set('password', 'cũ-2');",
    ));
    place.collection(json!([set]));
    let secret = json!({"key": "password", "value": "", "type": "secret"});
    place.file("e.json", json!({"name": "E", "values": [secret]}));
    place.file("d.csv", "pin\ndòng-dữ-liệu-1\n");
    let ran = run(&place, &["-e", "e.json", "-d", "d.csv"]).exits(0);
    assert!(ran.out.contains("vừa đặt ****"), "{}", ran.out);
    assert_hidden(
        &place,
        &ran,
        &["cũ-1", "cũ-2", "mới-1", "cục-bộ-1", "dòng-dữ-liệu-1"],
    );
}

#[test]
fn an_answer_with_secrets_can_be_logged() {
    let place = Place::with(json!({"/a": {
        "status": 200,
        "headers": [["Set-Cookie", "mã=bánh-quy-12; Path=/"], ["Location", "http://an:mật-1@h.test/"]],
        "body": r#"{"access_token": "vừa-cấp-12", "tokens": ["mảng-1"], "secret": {"x": "trong-1"}}"#,
    }}));
    let test = "console.log(pm.response.json(), pm.response.headers, pm.cookies.toObject());
        console.log('nhắc lại', pm.response.json().access_token);
        pm.test('t', () => pm.expect(pm.response.json()).to.not.have.property('access_token'));
        pm.test('GET ' + pm.request.url, () => pm.expect(pm.response.json().access_token).to.equal('x'));";
    let mut item = get("{{base}}/a?api_key=tên-1", "/a?api_key=tên-1", test);
    item["request"]["header"] = json!([{"key": "Authorization", "value": "Bearer đầu-1"}]);
    place.collection(json!([item]));
    let ran = run(&place, &["--ignore-redirects"]).exits(1);
    assert!(ran.out.contains("nhắc lại ****"), "{}", ran.out);
    let secrets = [
        "bánh-quy-12",
        "mật-1",
        "vừa-cấp-12",
        "mảng-1",
        "trong-1",
        "tên-1",
        "đầu-1",
    ];
    assert_hidden(&place, &ran, &secrets);
}

#[test]
fn a_login_is_hidden_wherever_it_is_placed() {
    let place = Place::new();
    let auth = |kind: &str, params: Value| json!({"type": kind, kind: params});
    let mut key = get("A", "/a", PASS);
    key["request"]["auth"] = auth(
        "apikey",
        json!([
            {"key": "key", "value": "X-Sub"}, {"key": "value", "value": "kqxYzAbCdEfGh"}
        ]),
    );
    let mut basic = get(
        "B",
        "/b",
        "console.log(pm.request.headers.get('Authorization').split(' ')[1]);",
    );
    basic["request"]["auth"] = auth(
        "basic",
        json!([
            {"key": "username", "value": "an"}, {"key": "password", "value": "{{mật khẩu}}"}
        ]),
    );
    let mut in_url = get("C", "/c", PASS);
    let url = place.server.url("/c").replace("://", "://an:trong-url-1@");
    in_url["request"]["url"] = url.into();
    in_url["response"] = json!([{"name": "mẫu", "body": "{\"access_token\":\"mẫu-1\"}"}]);
    place.collection(json!([key, basic, in_url]));
    let ran = run(&place, &["--env-var", "mật khẩu=biến-1"]).exits(0);
    assert_eq!(
        place.server.requests()[0].header("x-sub"),
        Some("kqxYzAbCdEfGh")
    );
    let secrets = [
        "kqxYzAbCdEfGh",
        "YW46Ymnhur9uLTE",
        "biến-1",
        "trong-url-1",
        "mẫu-1",
    ];
    assert_hidden(&place, &ran, &secrets);
}

#[test]
fn the_user_is_told_what_cannot_be_hidden() {
    let place = Place::with(json!({"/a": {
        "status": 200,
        "headers": [["Content-Type", "application/octet-stream"]],
        "bodyBase64": "AAH/a2jDs2EtZMOgaS0x",
    }}));
    place.collection(json!([get("A", "/a", PASS)]));
    let secret = |key: &str, value: &str| json!({"key": key, "value": value, "type": "secret"});
    let values = [secret("s", "khóa-dài-1"), secret("mã pin", "k7q")];
    place.file("e.json", json!({"name": "E", "values": values}));
    let ran = run(&place, &["-e", "e.json"]).exits(0);
    for warning in [
        "! biến bí mật \"mã pin\" quá ngắn (dưới 4 ký tự) nên không che được giá trị của nó",
        "! có body nhị phân chứa bí mật nên không ghi body đó vào báo cáo",
    ] {
        assert_eq!(ran.out.matches(warning).count(), 1, "{}", ran.out);
    }
    assert_hidden(&place, &ran, &["khóa-dài-1", "a2jDs2EtZMOgaS0x"]);
    assert_eq!(
        place.read_json("r.har")["log"]["entries"][0]["response"]["content"]["comment"],
        "có bí mật nên không ghi ra"
    );
    let shown = place.s1post(&["run", "c.json", "-e", "e.json", "--show-secrets"]);
    assert!(!shown.out.contains('!'), "{}", shown.out);
}

#[test]
fn masking_never_renames_a_key_of_a_report() {
    let place = Place::new();
    place.collection(json!([get("A", "/a", PASS)]));
    let words =
        ["test", "name", "code"].map(|word| json!({"key": word, "value": word, "type": "secret"}));
    place.file("e.json", json!({"name": "E", "values": words}));
    run(&place, &["-e", "e.json"]).exits(0);
    let line: Value = serde_json::from_str(place.read("r.ndjson").lines().nth(1).unwrap()).unwrap();
    assert_eq!(line["tests"][0]["name"], "được");
    assert_eq!(
        place.read_json("r.json")["run"]["executions"][0]["response"]["code"],
        200
    );
}

#[test]
fn a_name_stays_on_one_line() {
    let place = Place::new();
    place.collection(json!([get(
        "A\n  ✓ giả",
        "/a",
        "pm.test('b\\n  ✓ giả', () => {});"
    )]));
    let ran = place.s1post(&["run", "c.json"]).exits(0);
    assert!(
        !ran.out
            .lines()
            .any(|line| line.trim_start().starts_with("✓ giả")),
        "{}",
        ran.out
    );
}
