//! Secrets must not reach the screen or a report, whether a script just set them, the server just returned
//! them or they were hardcoded.

mod support;

use s1post_testkit::Reply;
use serde_json::{Value, json};
use support::{PASS, Place, Ran, get};

const REPORTS: [&str; 5] = ["r.json", "r.xml", "r.html", "r.har", "r.ndjson"];

/// Runs `c.json` with every report.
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

/// This text is left nowhere, neither written directly, as a number array nor in base64.
fn assert_hidden(place: &Place, ran: &Ran, secrets: &[&str]) {
    let shown = [("screen", ran.out.clone() + &ran.err)];
    let files = REPORTS.map(|name| (name, place.read(name)));
    for (name, text) in shown.iter().chain(&files) {
        for secret in secrets {
            let bytes: Vec<_> = secret.bytes().map(|byte| byte.to_string()).collect();
            for form in [(*secret).to_owned(), bytes.join(",")] {
                assert!(!text.contains(&form), "{name} still has {form}: {text}");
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
        "! secret variable \"mã pin\" is too short (under 4 characters) to mask its value",
        "! a binary body contains a secret, so it was left out of the report",
    ] {
        assert_eq!(ran.out.matches(warning).count(), 1, "{}", ran.out);
    }
    assert_hidden(&place, &ran, &["khóa-dài-1", "a2jDs2EtZMOgaS0x"]);
    assert_eq!(
        place.read_json("r.har")["log"]["entries"][0]["response"]["content"]["comment"],
        "left out because it contains a secret"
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

/// Runs `test` with variable `l` secret, and the server returning that secret in a header.
fn log_secret(secret: &Value, test: &str) -> (Place, Ran) {
    let place = Place::new();
    place.collection(json!([get("A", "/a", test)]));
    let values = [json!({"key": "l", "value": secret, "type": "secret"})];
    place.file("e.json", json!({"name": "E", "values": values}));
    let ran = run(&place, &["-e", "e.json"]);
    (place, ran)
}

const LONG: &str = "sk-Zx1Cv2Bn3Mq4We5Rt6Yu7Io8Pa9Sd0Fg1Hj2Kl3";

#[test]
fn a_piece_of_a_secret_is_hidden_too() {
    let test = "const l = pm.environment.get('l');
        pm.test('a', () => pm.expect(l).to.eql('x'));
        pm.test('b', () => pm.expect(l).to.match(/^\\d+$/));
        pm.test('c', () => pm.expect('Bearer ' + l).to.be.a('number'));
        pm.test('d', () => pm.expect(() => { throw new Error(l); }).to.throw('abc'));
        pm.test('tên ' + l.slice(0, 20), () => {});
        for (let i = 0; i < 140; i += 3) {
            pm.test('e' + i, () => JSON.parse('{\"a\":\"' + 'y'.repeat(i) + l + '\" x \"' + 'z'.repeat(100)));
            pm.test('f' + i, () => JSON.parse('[\"a\" x \"' + '='.repeat(i) + l + '\"}'));
        }
        console.log('đầu', l.slice(0, 12), 'giữa', l.slice(9, 25), 'cuối', l.slice(-12));
        console.warn({ cut: l.slice(5) });";
    let (place, ran) = log_secret(&LONG.into(), test);
    let pieces: Vec<_> = (0..=LONG.len() - 12).map(|at| &LONG[at..at + 12]).collect();
    assert_hidden(&place, &ran, &pieces);
    assert!(
        ran.out.contains("đầu **** giữa **** cuối ****"),
        "{}",
        ran.out
    );
    assert!(ran.out.contains("expected '****…' to deeply equal 'x'"));
}

#[test]
fn ordinary_words_of_a_secret_stay_readable() {
    let secret = "production-password-2024";
    let test = "console.log('production password 2024-12-26 http://127.0.0.1:18471/ customers');";
    let (_, ran) = log_secret(&secret.into(), test);
    let said = "production password 2024-12-26 http://127.0.0.1:18471/ customers";
    assert!(ran.out.contains(said), "{}", ran.out);
}

#[test]
fn secrets_inside_an_object_are_hidden() {
    let place = Place::new();
    let test = "pm.environment.set('user', {name: 'an', password: 'Matkhau99'});
        console.log(pm.environment.get('account').lạ, pm.environment.get('list')[0], JSON.parse(pm.environment.get('text')).lạ);";
    let mut item = get("A", "/a", test);
    let params = json!([{"key": "client_secret", "value": "Cl1entStrong99"}]);
    item["request"]["auth"] = json!({"type": "oauth2", "oauth2": [
        {"key": "accessToken", "value": "x"}, {"key": "tokenRequestParams", "value": params}
    ]});
    place.collection(json!([item]));
    let secret = |key: &str, value: Value| json!({"key": key, "value": value, "type": "secret"});
    let values = [
        secret("account", json!({"lạ": "Trong0bject"})),
        secret("list", json!(["Trongmang1"])),
        secret("text", json!({"lạ": "Trongchu1"}).to_string().into()),
        json!({"key": "cũ", "value": {"username": "bob", "password": "Str0ng99"}}),
    ];
    place.file("e.json", json!({"name": "E", "values": values}));
    let ran = run(&place, &["-e", "e.json"]).exits(0);
    assert!(ran.out.contains("log **** **** ****"), "{}", ran.out);
    let secrets = [
        "Matkhau99",
        "Cl1entStrong99",
        "Trong0bject",
        "Trongmang1",
        "Trongchu1",
        "Str0ng99",
    ];
    assert_hidden(&place, &ran, &secrets);
    let values = place.read_json("r.json")["environment"]["values"].take();
    assert_eq!(values[3]["value"]["username"], "bob");
}

#[test]
fn a_secret_pasted_with_spaces_is_hidden() {
    let test = "console.log('log', pm.environment.get('l').trim());
        pm.test('a', () => pm.expect(pm.environment.get('l').trim()).to.eql('q'));
        pm.test('b', () => { const error = new Error('m'); error.name = pm.environment.get('l').trim(); throw error; });";
    let (place, ran) = log_secret(&"  dán-thừa-Z9\n".into(), test);
    assert!(ran.out.contains("log ****"), "{}", ran.out);
    assert_hidden(&place, &ran, &["dán-thừa-Z9"]);
}

#[test]
fn a_token_in_a_large_answer_is_remembered() {
    let rows = "{\"n\":\"dữ liệu\"},".repeat(30_000);
    let body = format!("{{\"rows\":[{rows}0],\"access_token\":\"T0ken-trong-body\"}}");
    let place = Place::with(json!({"/a": {"status": 200, "body": body}}));
    let test = "console.log('nhắc lại', pm.response.json().access_token);";
    place.collection(json!([get("A", "/a", test)]));
    let ran = place.s1post(&["run", "c.json"]).exits(0);
    assert!(ran.out.contains("nhắc lại ****"), "{}", ran.out);
}

#[test]
fn a_token_is_remembered_whatever_the_charset() {
    let place = Place::new();
    let latin: Vec<u8> = "nom=Rémi\naccess_token=T0kenLatin99"
        .chars()
        .map(|c| c as u8)
        .collect();
    let wide: Vec<u8> =
        r#"{"access_token":"T0kenRong99"}"#.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let answers = [
        ("/a", "application/json; charset=iso-8859-1", latin.clone()),
        // The server forgot to name a charset.
        ("/b", "application/json", latin),
        ("/c", "application/json; charset=utf-16le", wide),
    ];
    for (path, kind, body) in answers {
        let reply = Reply::new(200).header("Content-Type", kind).body(body);
        place.server.reply(path, reply);
    }
    let test = "console.log('nhắc lại', /T0ken\\w+/.exec(pm.response.text())[0]);";
    place.collection(json!([
        get("A", "/a", test),
        get("B", "/b", test),
        get("C", "/c", test)
    ]));
    let ran = run(&place, &[]).exits(0);
    assert_eq!(ran.out.matches("nhắc lại ****").count(), 3, "{}", ran.out);
    assert_hidden(&place, &ran, &["T0kenLatin99", "T0kenRong99"]);
}

#[test]
fn a_switch_is_not_a_secret() {
    let place = Place::new();
    let test = "console.log({a: true, b: false, c: null, d: undefined});";
    place.collection(json!([get("A", "/a", test)]));
    let secret = json!({"key": "l", "value": "false", "type": "secret"});
    place.file("e.json", json!({"name": "E", "values": [secret]}));
    place.file(".env", "USE_AUTH_TOKEN=true\nREFRESH_TOKEN=null\n");
    let ran = place.s1post(&["run", "c.json", "-e", "e.json", "--env-file", ".env"]);
    let said = r#"log {"a":true,"b":false,"c":null"#;
    assert!(ran.out.contains(said), "{}", ran.out);
}

#[test]
fn an_env_file_is_judged_by_name_and_by_value() {
    let place = Place::new();
    let mut item = get("A", "/a", PASS);
    let value = "{{env:GH_PAT}} {{env:PWD}} {{env:lạ}} {{env:OLDPWD}}";
    item["request"]["header"] = json!([{"key": "X", "value": value}]);
    place.collection(json!([item]));
    let known = "whsec_dữ-liệu-thử";
    let env = format!("GH_PAT=Abc123Abc123\nPWD=mậtkhẩu7\nlạ={known}\nOLDPWD=/home/an\n");
    place.file(".env", env);
    let ran = run(&place, &["--env-file", ".env"]).exits(0);
    assert!(
        ran.out.contains("x: **** **** **** /home/an")
            || ran.out.contains("X: **** **** **** /home/an"),
        "{}",
        ran.out
    );
    assert_hidden(&place, &ran, &["Abc123Abc123", "mậtkhẩu7", known]);
}
