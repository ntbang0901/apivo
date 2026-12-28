use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};

use crate::support::{Bench, request};

/// A collection with ordinary variables, secret ones and a few values only this machine knows.
async fn shop(bench: &Bench, extra: Value) -> String {
    let mut doc = json!({
        "kind": "collection", "name": "Cửa hàng",
        "variables": [
            { "name": "base", "value": "https://api.example.com/v1" },
            { "name": "user", "value": "an" },
            { "name": "token", "secret": true },
            { "name": "password", "secret": true },
        ],
    });
    let own = extra.as_object().unwrap().clone();
    doc.as_object_mut().unwrap().extend(own);
    let shop = bench.add(None, doc).await;
    for (name, value) in [("token", "bi-mat-9f3a"), ("password", "mật khẩu 77")] {
        let set = json!({ "scope": shop, "name": name, "value": value, "secret": true });
        bench.call("variables.set", set).await;
    }
    shop
}

fn compose(parent: &str, extra: Value) -> Value {
    let mut doc = json!({ "name": "Nháp", "method": "GET", "url": "{{base}}/don-hang" });
    let own = extra.as_object().unwrap().clone();
    doc.as_object_mut().unwrap().extend(own);
    json!({ "doc": doc, "parent": parent })
}

async fn create(bench: &Bench, target: &str, request: &Value) -> Value {
    with(bench, target, request, true, false).await
}

async fn with(bench: &Bench, target: &str, request: &Value, resolve: bool, secrets: bool) -> Value {
    let params = json!({
        "request": request, "target": target, "resolve": resolve, "secrets": secrets,
    });
    bench.call("snippet.create", params).await
}

fn code(view: &Value) -> &str {
    view["code"].as_str().unwrap()
}

fn has(view: &Value, note: Value) -> bool {
    view["notes"].as_array().unwrap().contains(&note)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_token_fetched_when_sending_leaves_a_gap_and_nothing_is_fetched() {
    let bench = Bench::new().await;
    let server = Server::start();
    let shop = shop(&bench, json!({})).await;
    let auth = json!({ "type": "oauth2", "grant_type": "client_credentials", "clientId": "a",
        "accessTokenUrl": server.url("/token"), "headerPrefix": "Token" });
    let view = with(
        &bench,
        "curl",
        &compose(&shop, json!({ "auth": auth })),
        true,
        true,
    )
    .await;
    assert!(code(&view).contains("Authorization: Token ****"), "{view}");
    assert!(
        has(&view, json!({ "kind": "loginFetched", "login": "oauth2" })),
        "{view}"
    );
    let auth = json!({ "type": "loginRequest", "request": "x", "path": "$.t", "addTokenTo": "queryParams" });
    let view = with(
        &bench,
        "curl",
        &compose(&shop, json!({ "auth": auth })),
        true,
        true,
    )
    .await;
    assert!(code(&view).contains("access_token=****"), "{view}");
    assert_eq!(server.trail(), "");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_secret_stays_a_name_until_it_is_asked_for() {
    let bench = Bench::new().await;
    let auth = json!({ "auth": { "type": "bearer", "token": "{{token}}" } });
    let shop = shop(&bench, auth).await;
    let request = compose(&shop, json!({}));

    let hidden = create(&bench, "curl", &request).await;
    assert_eq!(
        code(&hidden),
        "curl --location 'https://api.example.com/v1/don-hang' \\\n\
         --header 'Authorization: Bearer {{token}}'"
    );
    assert_eq!(
        hidden["notes"],
        json!([{ "kind": "secrets", "names": ["token"] }])
    );

    let shown = with(&bench, "curl", &request, true, true).await;
    assert!(code(&shown).contains("Bearer bi-mat-9f3a"), "{shown}");
    assert_eq!(shown["notes"], json!([]));

    let kept = with(&bench, "curl", &request, false, true).await;
    assert!(code(&kept).contains("'{{base}}/don-hang'"), "{kept}");
    assert!(code(&kept).contains("Bearer {{token}}"), "{kept}");
    assert_eq!(kept["notes"], json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn basic_login_is_given_to_the_tool_or_masked() {
    let bench = Bench::new().await;
    let shop = shop(&bench, json!({})).await;
    let auth = json!({ "type": "basic", "username": "{{user}}", "password": "{{password}}" });
    let request = compose(&shop, json!({ "auth": auth }));

    let curl = create(&bench, "curl", &request).await;
    assert!(code(&curl).contains("--user 'an:{{password}}'"), "{curl}");

    let raw = create(&bench, "http", &request).await;
    assert!(code(&raw).contains("Authorization: Basic ****"), "{raw}");
    assert!(
        has(&raw, json!({ "kind": "loginMasked", "login": "basic" })),
        "{raw}"
    );

    let raw = with(&bench, "http", &request, true, true).await;
    assert!(
        code(&raw).contains("Authorization: Basic YW46beG6rXQga2jhuql1IDc3"),
        "{raw}"
    );
    let raw = with(&bench, "http", &request, false, true).await;
    assert!(
        has(&raw, json!({ "kind": "loginUnfilled", "login": "basic" })),
        "{raw}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_address_variable_holding_a_key_is_still_readable() {
    let bench = Bench::new().await;
    let link = "https://api.example.com/v1?api_token=9f3a71c2d0e1";
    let variables = json!({ "variables": [{ "name": "link", "value": link }] });
    let shop = shop(&bench, variables).await;
    let request = compose(&shop, json!({ "url": "{{link}}" }));

    let view = create(&bench, "curl", &request).await;
    assert!(
        code(&view).contains("'https://api.example.com/v1?api_token=****'"),
        "{view}"
    );
    assert!(has(&view, json!({ "kind": "masked" })), "{view}");

    let view = with(&bench, "curl", &request, true, true).await;
    assert!(code(&view).contains(link), "{view}");
}

#[tokio::test(flavor = "multi_thread")]
async fn values_typed_straight_into_the_request_are_masked_too() {
    let bench = Bench::new().await;
    let shop = shop(&bench, json!({})).await;
    let request = compose(
        &shop,
        json!({
            "method": "POST",
            "url": "https://an:go-thang-1@api.example.com/a?api_key=go-thang-2&trang=2&gui=bi-mat-9f3a",
            "headers": [
                { "name": "X-Api-Key", "value": "go-thang-3", "enabled": true },
                { "name": "Cookie", "value": "sid={{token}}; nen=toi", "enabled": true },
            ],
            "body": { "type": "json", "text": "{\"password\": \"go-thang-4\", \"tên\": \"An\"}" },
        }),
    );
    let view = create(&bench, "curl", &request).await;
    assert!(!code(&view).contains("go-thang"), "{view}");
    assert!(!code(&view).contains("bi-mat"), "{view}");
    for part in [
        "an:****",
        "api_key=****&trang=2&gui=****",
        "sid={{token}}; nen=toi",
        "\"tên\": \"An\"",
    ] {
        assert!(code(&view).contains(part), "{part}: {view}");
    }
    assert!(has(&view, json!({ "kind": "masked" })), "{view}");

    let view = with(&bench, "curl", &request, true, true).await;
    for number in 1..=4 {
        assert!(
            code(&view).contains(&format!("go-thang-{number}")),
            "{view}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_variable_without_a_value_is_named_wherever_it_stands() {
    let bench = Bench::new().await;
    let cases = [
        ("{{may_chu}}/a", "'{{may_chu}}/a'"),
        (
            "{{giao_thuc}}://h.example.com/a",
            "'{{giao_thuc}}://h.example.com/a'",
        ),
        (
            "http://h.example.com:{{cong}}/a?q={{q}}",
            "'http://h.example.com:{{cong}}/a?q={{q}}'",
        ),
        (
            "https://h.example.com/{{một {{hai}}}}",
            "'https://h.example.com/{{một {{hai}}}}'",
        ),
    ];
    for (url, wanted) in cases {
        let request = json!({ "doc": { "name": "Nháp", "method": "GET", "url": url } });
        let view = create(&bench, "curl", &request).await;
        assert!(code(&view).contains(wanted), "{view}");
        assert_eq!(view["notes"][0]["kind"], "missing", "{view}");
        assert_eq!(view["notes"].as_array().unwrap().len(), 1, "{view}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_method_can_be_a_variable_too() {
    let bench = Bench::new().await;
    let shop = shop(&bench, json!({})).await;
    let request = compose(&shop, json!({ "method": "{{cach_goi}}" }));
    let view = create(&bench, "curl", &request).await;
    assert!(code(&view).contains("--request '{{cach_goi}}'"), "{view}");
    assert_eq!(
        view["notes"],
        json!([{ "kind": "missing", "names": ["cach_goi"] }])
    );
    let view = with(&bench, "http", &request, false, false).await;
    assert!(code(&view).starts_with("{{cach_goi}} /don-hang"), "{view}");
}

/// An ordinary variable in a password field: keeping the name tells the reader what to fill in.
#[tokio::test(flavor = "multi_thread")]
async fn a_variable_in_a_password_field_keeps_its_name_in_every_kind_of_body() {
    let bench = Bench::new().await;
    let variables = json!([
        { "name": "mat_khau", "value": "tên-chó-nhà-tôi" }, { "name": "ma_pin", "value": "778899" },
        { "name": "ten", "value": "An" },
    ]);
    let shop = shop(&bench, json!({ "variables": variables })).await;
    let text = r#"{"password": "{{mat_khau}}", "secret": {{ma_pin}}, "tên": "{{ten}}"}"#;
    let part = |name: &str, value: &str| json!({ "name": name, "value": value });
    let fields = json!([part("password", "{{mat_khau}}"), part("tên", "{{ten}}")]);
    let graphql = json!({ "type": "graphql", "query": "{ a }", "variables": text });
    for (body, pin) in [
        (json!({ "type": "json", "text": text }), true),
        (graphql, true),
        (json!({ "type": "form", "form": fields }), false),
        (json!({ "type": "multipart", "parts": fields }), false),
    ] {
        let request = compose(&shop, json!({ "method": "POST", "body": body }));
        let view = create(&bench, "curl", &request).await;
        assert!(code(&view).contains("{{mat_khau}}"), "{view}");
        assert!(!code(&view).contains("{{ten}}"), "{view}");
        assert!(!code(&view).contains("****"), "{view}");
        assert!(!view.to_string().contains("tên-chó-nhà-tôi"), "{view}");
        assert_eq!(code(&view).contains("{{ma_pin}}"), pin, "{view}");
        assert!(!view.to_string().contains("778899"), "{view}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn cookies_and_relative_files_are_mentioned() {
    let server = Server::start();
    server.reply(
        "/vao",
        Reply::new(200).header("Set-Cookie", "phien=bi-mat-cookie; Path=/"),
    );
    let bench = Bench::new().await;
    let to = |path: &str, extra: Value| {
        let mut doc = json!({ "name": "Nháp", "method": "POST", "url": server.url(path) });
        let own = extra.as_object().unwrap().clone();
        doc.as_object_mut().unwrap().extend(own);
        json!({ "doc": doc })
    };
    bench.send(to("/vao", json!({}))).await;
    let view = create(&bench, "curl", &to("/x", json!({}))).await;
    assert_eq!(
        view["notes"],
        json!([{ "kind": "cookies", "names": ["phien"] }])
    );
    assert!(!view.to_string().contains("bi-mat-cookie"), "{view}");
    let off = json!({ "settings": { "useCookies": false } });
    let view = create(&bench, "curl", &to("/x", off)).await;
    assert_eq!(view["notes"], json!([]));

    std::fs::write(bench.root().join("a.bin"), "x").unwrap();
    let file = |path: &str| {
        let body = json!({ "type": "file", "file": path });
        json!({ "body": body, "settings": { "useCookies": false } })
    };
    let root = bench.root();
    let view = create(&bench, "curl", &to("/x", file("a.bin"))).await;
    assert!(
        has(
            &view,
            json!({ "kind": "files", "folder": root.display().to_string() })
        ),
        "{view}"
    );
    let whole = root.join("a.bin").display().to_string();
    let view = create(&bench, "curl", &to("/x", file(&whole))).await;
    assert_eq!(view["notes"], json!([]), "{view}");
    // A web page cannot read paths, so mentioning the directory only confuses.
    let view = create(&bench, "js-fetch", &to("/x", file("a.bin"))).await;
    assert_eq!(view["notes"], json!([{ "kind": "gap", "gap": "pickFile" }]));
}

/// Removing the field would leave an empty form, and curl would no longer POST.
#[tokio::test(flavor = "multi_thread")]
async fn a_file_not_chosen_yet_is_left_for_the_reader_to_fill_in() {
    let bench = Bench::new().await;
    for files in [json!([]), json!(["{{trong}}"])] {
        let part = json!({ "name": "ảnh", "type": "file", "files": files });
        let request = json!({ "doc": {
            "name": "Nháp", "method": "POST", "url": "http://a.test/x",
            "body": { "type": "multipart", "parts": [part] },
        } });
        let empty = json!({ "name": "trong", "value": "", "scope": "globals", "secret": false });
        bench.call("variables.set", empty).await;
        let view = create(&bench, "curl", &request).await;
        assert!(code(&view).contains("ảnh=@\"/path/to/file\""), "{view}");
        let note = json!({ "kind": "unchosen", "names": ["ảnh"] });
        assert_eq!(view["notes"], json!([note]), "{view}");
        // A web page lets the user pick files, so nothing is missing.
        let view = create(&bench, "js-fetch", &request).await;
        assert!(!has(&view, note), "{view}");
    }

    let request = json!({ "doc": {
        "name": "Nháp", "method": "POST", "url": "http://a.test/x", "body": { "type": "file" },
    } });
    let view = create(&bench, "curl", &request).await;
    assert!(code(&view).contains("@/path/to/file"), "{view}");
    assert_eq!(
        view["notes"],
        json!([{ "kind": "unchosen", "names": [] }]),
        "{view}"
    );
}

/// A file stored in the request is not on disk yet, so say so for the user to save it first.
#[tokio::test(flavor = "multi_thread")]
async fn a_file_embedded_in_the_request_is_named_and_mentioned() {
    let bench = Bench::new().await;
    let with_file = |file: Value| {
        let body = json!({ "type": "multipart", "parts": [file] });
        let doc =
            json!({ "name": "Nháp", "method": "POST", "url": "http://a.test/x", "body": body });
        json!({ "doc": doc })
    };
    let named = with_file(json!({
        "name": "avatar", "type": "file", "content": "bsO0aSBkdW5n", "fileName": "anh/thẻ.png",
    }));
    let view = create(&bench, "curl", &named).await;
    assert!(code(&view).contains("avatar=@"), "{view}");
    assert!(code(&view).contains("thẻ.png"), "{view}");
    assert!(!code(&view).contains("bsO0aSBkdW5n"), "{view}");
    let embedded = |name: &str| json!({ "kind": "embedded", "names": [name] });
    assert!(has(&view, embedded("thẻ.png")), "{view}");
    let folder = bench.root().display().to_string();
    assert!(
        has(&view, json!({ "kind": "files", "folder": folder })),
        "{view}"
    );

    let unnamed = with_file(json!({ "name": "avatar", "type": "file", "content": "bsO0aSBkdW5n" }));
    let view = create(&bench, "python-requests", &unnamed).await;
    assert!(code(&view).contains("open('avatar'"), "{view}");
    assert!(has(&view, embedded("avatar")), "{view}");

    let off = with_file(json!({
        "name": "avatar", "type": "file", "content": "bsO0aSBkdW5n", "enabled": false,
    }));
    let view = create(&bench, "curl", &off).await;
    assert_eq!(view["notes"], json!([]), "{view}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_broken_part_does_not_take_the_rest_with_it() {
    let bench = Bench::new().await;
    let request = json!({ "doc": {
        "name": "Nháp", "method": "POST", "url": "http://api.example.com:cổng/a",
        "headers": [{ "name": "X-Một", "value": "1", "enabled": true }],
        "body": { "type": "multipart", "parts": [
            { "name": "ảnh", "type": "file", "files": ["không có.png"], "enabled": true },
            { "name": "tên", "value": "An", "enabled": true },
        ] },
    } });
    let view = create(&bench, "curl", &request).await;
    for part in [
        "http://api.example.com:cổng/a",
        "ảnh=@\"không có.png\"",
        "tên=An",
    ] {
        assert!(code(&view).contains(part), "{part}: {view}");
    }
    let notes = view["notes"].as_array().unwrap();
    assert_eq!(notes.len(), 3, "{view}");
    assert!(
        notes[0]["text"].as_str().unwrap().contains("không có.png"),
        "{view}"
    );
    assert!(
        notes[1]["text"].as_str().unwrap().contains("port"),
        "{view}"
    );

    let request = json!({ "doc": { "name": "Nháp", "method": "GET", "url": " " } });
    let view = create(&bench, "curl", &request).await;
    assert_eq!(view["code"], "");
    assert_eq!(view["blank"], true);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_code_follows_what_the_parents_say() {
    let bench = Bench::new().await;
    let shop = shop(
        &bench,
        json!({
            "auth": { "type": "awsv4", "accessKey": "{{user}}", "secretKey": "{{password}}", "region": "eu-west-1" },
            "settings": { "followRedirects": false, "timeoutMs": 2500, "verifyTls": false },
            "scripts": { "beforeRequest": "pm.variables.set('a', 1)" },
        }),
    )
    .await;
    let folder = json!({ "kind": "folder", "name": "Đơn" });
    let folder = bench.add(Some(&shop), folder).await;
    let id = bench.add(Some(&folder), request("Xem", "{{base}}/x")).await;
    let doc = json!({ "name": "Xem", "method": "GET", "url": "{{base}}/dang-sua" });
    let request = json!({ "doc": doc, "item": id });

    let view = create(&bench, "curl", &request).await;
    for part in [
        "/dang-sua",
        "aws:amz:eu-west-1:execute-api",
        "'{{user}}:{{password}}'",
        "--max-time 2.5",
        "--insecure",
    ] {
        assert!(code(&view).contains(part), "{part}: {view}");
    }
    assert!(!code(&view).contains("--location"), "{view}");
    assert!(has(&view, json!({ "kind": "scripts" })), "{view}");

    let view = create(&bench, "go", &request).await;
    assert!(code(&view).contains("AWS4-HMAC-SHA256 ****"), "{view}");
    assert!(
        has(&view, json!({ "kind": "loginMasked", "login": "awsv4" })),
        "{view}"
    );
    let view = with(&bench, "go", &request, true, true).await;
    assert!(code(&view).contains("Credential=an/"), "{view}");
    assert!(
        has(&view, json!({ "kind": "loginExpires", "login": "awsv4" })),
        "{view}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_login_the_library_lacks_is_said() {
    let bench = Bench::new().await;
    let shop = shop(&bench, json!({})).await;
    let auth = json!({ "type": "digest", "username": "an", "password": "{{password}}" });
    let request = compose(&shop, json!({ "auth": auth }));
    let view = create(&bench, "go", &request).await;
    assert!(
        has(
            &view,
            json!({ "kind": "loginUnsupported", "login": "digest" })
        ),
        "{view}"
    );
    let view = create(&bench, "curl", &request).await;
    assert!(code(&view).contains("--digest"), "{view}");
}

#[tokio::test(flavor = "multi_thread")]
async fn every_language_is_listed_with_its_options() {
    let bench = Bench::new().await;
    let list = bench.call("snippet.targets", json!({})).await;
    let list = list.as_array().unwrap();
    assert!(list.len() >= 30);
    for target in list {
        assert!(
            !target["options"].as_array().unwrap().is_empty(),
            "{target}"
        );
    }
    let params = json!({
        "request": { "doc": { "name": "a", "method": "GET", "url": "h.example.com" } },
        "target": "curl", "resolve": true, "secrets": false, "options": { "longFlags": false },
    });
    let view = bench.call("snippet.create", params).await;
    assert_eq!(code(&view), "curl -L 'http://h.example.com/'");
    let params = json!({
        "request": { "doc": { "name": "a", "method": "GET", "url": "h.example.com" } },
        "target": "cobol", "resolve": true, "secrets": false,
    });
    assert!(
        bench
            .fails("snippet.create", params)
            .await
            .message
            .contains("cobol")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn functions_are_worked_out_unless_they_would_reveal_a_secret() {
    let bench = Bench::new().await;
    let shop = shop(&bench, json!({})).await;
    let headers = [
        ("A", "{{user | base64}}"),
        ("B", "{{token | sha256}}"),
        ("C", "{{?Mã OTP}}"),
        ("D", "{{$response('Đăng nhập', '$.token')}}"),
        ("E", "{{lạ | hex}}"),
    ];
    let headers = headers.map(|(name, value)| json!({ "name": name, "value": value }));
    let request = compose(&shop, json!({ "headers": headers }));
    let view = create(&bench, "curl", &request).await;
    for line in [
        "'A: YW4='",
        "'B: {{token | sha256}}'",
        "'C: {{?Mã OTP}}'",
        "'D: {{$response(",
        "'E: {{lạ | hex}}'",
    ] {
        assert!(code(&view).contains(line), "{line}: {}", code(&view));
    }
    assert!(
        has(
            &view,
            json!({ "kind": "missing", "names": ["?Mã OTP", "lạ | hex"] })
        ),
        "{}",
        view["notes"]
    );

    let open = with(&bench, "curl", &request, true, true).await;
    assert!(!code(&open).contains("{{token"));
    let plain = with(&bench, "curl", &request, false, false).await;
    assert!(code(&plain).contains("'A: {{user | base64}}'"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_token_count_is_not_a_secret() {
    let bench = Bench::new().await;
    let shop = shop(&bench, json!({})).await;
    let text = r#"{"max_tokens": 16, "refresh_token": "rt-8842-aa"}"#;
    let body = json!({ "type": "json", "text": text });
    let request = compose(&shop, json!({ "method": "POST", "body": body }));
    let view = create(&bench, "curl", &request).await;
    assert!(
        code(&view).contains(r#""max_tokens": 16"#),
        "{}",
        code(&view)
    );
    assert!(!code(&view).contains("rt-8842-aa"), "{}", code(&view));
}
