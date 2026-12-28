//! Getting tokens like a user: sign in on the "browser", paste the address, device code, then send.

use std::{
    io::{Read, Write},
    net::TcpStream,
    time::Duration,
};

use s1post_service::{AppEvent, Events};
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};

use crate::support::{Bench, heard, request};

fn oauth(server: &Server, extra: Value) -> Value {
    let mut auth = json!({
        "type": "oauth2", "grant_type": "authorization_code_with_pkce",
        "authUrl": server.url("/login"), "accessTokenUrl": server.url("/token"),
        "clientId": "ứng dụng", "clientSecret": "b1mat-cua-app", "scope": "đọc ghi",
    });
    let extra = extra.as_object().unwrap().clone();
    auth.as_object_mut().unwrap().extend(extra);
    auth
}

fn draft(server: &Server, auth: Value) -> Value {
    json!({ "doc": { "name": "Đơn", "method": "GET", "url": server.url("/don"), "auth": auth } })
}

fn token(value: &str) -> Reply {
    let body = json!({ "access_token": value, "refresh_token": format!("lam-moi-{value}"),
        "token_type": "Bearer", "expires_in": 3600 });
    Reply::json(&body)
}

fn visit(address: &str) -> String {
    let (host, path) = address
        .strip_prefix("http://")
        .unwrap()
        .split_once('/')
        .unwrap();
    ask(
        host,
        &format!("GET /{path} HTTP/1.1\r\nHost: {host}\r\n\r\n"),
    )
}

fn ask(host: &str, request: &str) -> String {
    let mut stream = TcpStream::connect(host).unwrap();
    stream.write_all(request.as_bytes()).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer
}

fn query(url: &str, name: &str) -> String {
    let pairs = url.split_once('?').unwrap().1.split('&');
    let found = pairs.filter_map(|pair| pair.split_once('='));
    let value = found.into_iter().find(|(own, _)| *own == name).unwrap().1;
    value.replace("%3A", ":").replace("%2F", "/")
}

async fn finished(events: &mut Events) -> Value {
    let last = |event: &AppEvent| {
        matches!(event, AppEvent::LoginChanged { login }
            if serde_json::to_value(login.state).unwrap() != "waiting"
                && serde_json::to_value(login.state).unwrap() != "exchanging")
    };
    let AppEvent::LoginChanged { login } = heard(events, last).await else {
        unreachable!()
    };
    serde_json::to_value(login).unwrap()
}

async fn begin(bench: &Bench, request: &Value) -> Value {
    bench
        .call("login.begin", json!({ "login": "l1", "request": request }))
        .await
}

fn asked(server: &Server, path: &str) -> Vec<String> {
    let requests = server.requests().into_iter();
    let mine = requests.filter(|request| request.target() == path);
    mine.map(|request| request.text()).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn signing_in_on_the_browser_gives_the_request_its_token() {
    let server = Server::start();
    server.reply("/token", token("m1"));
    let bench = Bench::new().await;
    let mut events = bench.app.events();
    let draft = draft(&server, oauth(&server, json!({})));

    let refused = bench.send(draft.clone()).await;
    assert_eq!(refused["state"], "notSent");
    assert_eq!(refused["error"]["kind"], "loginNeeded");

    let login = begin(&bench, &draft).await;
    assert_eq!(login["state"], "waiting");
    let url = login["step"]["url"].as_str().unwrap();
    let callback = login["step"]["callback"].as_str().unwrap();
    assert!(callback.starts_with("http://127.0.0.1:"), "{callback}");
    assert_eq!(query(url, "redirect_uri"), callback);
    assert_eq!(query(url, "code_challenge_method"), "S256");

    // A foreign page calling in is rejected, and the app keeps waiting for the user.
    let page = visit(&format!("{callback}?code=la&state=doan-mo"));
    assert!(
        page.starts_with("HTTP/1.1 400") && page.contains("state does not match"),
        "{page}"
    );
    assert!(visit(&callback.replace("/callback", "/favicon.ico")).starts_with("HTTP/1.1 404"));
    assert_eq!(asked(&server, "/token").len(), 0);

    let state = query(url, "state");
    let page = visit(&format!("{callback}?code=ma-1&state={state}"));
    assert!(page.contains("Đăng nhập xong"), "{page}");
    let last = finished(&mut events).await;
    assert_eq!(last["state"], "done");
    assert_eq!(last["token"]["active"], true);
    let form = &asked(&server, "/token")[0];
    assert!(
        form.contains("code=ma-1") && form.contains("code_verifier="),
        "{form}"
    );

    let sent = bench.send(draft.clone()).await;
    assert_eq!(sent["state"], "answered");
    let requests = server.requests();
    assert_eq!(
        requests.last().unwrap().header("authorization"),
        Some("Bearer m1")
    );

    let status = bench
        .call("token.status", json!({ "request": draft }))
        .await;
    assert_eq!(
        status["tokens"][0]["from"]["grant"],
        "authorization_code_with_pkce"
    );
    assert_eq!(status["listens"], true);
    assert_eq!(status["tokens"][0]["hasRefreshToken"], true);
    let id = status["tokens"][0]["id"].as_str().unwrap();
    let values = bench.call("token.reveal", json!({ "id": id })).await;
    assert_eq!(values["refresh"], "lam-moi-m1");
    assert!(!bench.files().contains("m1"));
    let console = bench.call("console.list", json!({})).await;
    let shown = console.to_string();
    assert!(shown.contains("/token"));
    let bench = bench.restart().await;
    let tokens = bench.call("token.list", json!({})).await;
    assert_eq!(tokens.as_array().unwrap().len(), 1, "mở lại app vẫn còn");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_address_can_be_pasted_when_the_callback_is_elsewhere() {
    let server = Server::start();
    server.reply("/token", token("m2"));
    let bench = Bench::new().await;
    let mut events = bench.app.events();
    let elsewhere = "https://cong-ty.vn/xong";
    let draft = draft(
        &server,
        oauth(&server, json!({ "redirect_uri": elsewhere })),
    );
    let login = begin(&bench, &draft).await;
    assert_eq!(login["step"]["listens"], false);
    let paste = |address: String| json!({ "login": "l1", "address": address });
    let error = bench.fails("login.answer", paste("linh tinh".into())).await;
    assert!(
        error.message.contains("không có mã đăng nhập"),
        "{}",
        error.message
    );
    let error = bench
        .fails(
            "login.answer",
            paste(format!("{elsewhere}?code=x&state=sai")),
        )
        .await;
    assert!(
        error.message.contains("state does not match"),
        "{}",
        error.message
    );
    let state = query(login["step"]["url"].as_str().unwrap(), "state");
    let good = paste(format!(" {elsewhere}?code=x&state={state} "));
    bench.call("login.answer", good.clone()).await;
    assert_eq!(finished(&mut events).await["state"], "done");
    let error = bench.fails("login.answer", good).await;
    assert!(error.message.contains("has ended"));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_error_from_the_provider_is_told_in_its_own_words() {
    let server = Server::start();
    let refused = json!({ "error": "invalid_client", "error_description": "Sai khóa rồi" });
    server.reply("/token", Reply::json(&refused).status(401));
    let bench = Bench::new().await;
    let mut events = bench.app.events();
    let login = begin(&bench, &draft(&server, oauth(&server, json!({})))).await;
    let step = &login["step"];
    let state = query(step["url"].as_str().unwrap(), "state");
    let callback = step["callback"].as_str().unwrap();
    let page = visit(&format!("{callback}?code=x&state={state}"));
    assert!(page.contains("invalid_client"), "{page}");
    let last = finished(&mut events).await;
    let error = last["error"].as_str().unwrap();
    assert!(
        error.contains("invalid_client: Sai khóa rồi") && error.contains("client secret sai"),
        "{error}"
    );
    assert!(
        bench
            .call("token.list", json!({}))
            .await
            .as_array()
            .unwrap()
            .is_empty()
    );
    let console = bench.call("console.list", json!({})).await.to_string();
    let masked = console.replace("\"value\":\"Basic", "");
    assert!(masked.contains("/token") && !masked.contains("b1mat-cua-app"));
}

#[tokio::test(flavor = "multi_thread")]
async fn cancelling_closes_the_port() {
    let server = Server::start();
    let bench = Bench::new().await;
    let mut events = bench.app.events();
    let login = begin(&bench, &draft(&server, oauth(&server, json!({})))).await;
    let callback = login["step"]["callback"].as_str().unwrap().to_owned();
    assert_eq!(
        bench.call("login.cancel", json!({ "login": "l1" })).await,
        true
    );
    assert_eq!(finished(&mut events).await["state"], "cancelled");
    let host = callback
        .strip_prefix("http://")
        .unwrap()
        .split('/')
        .next()
        .unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(TcpStream::connect(host).is_err());
    assert_eq!(
        bench.call("login.cancel", json!({ "login": "l1" })).await,
        false
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_login_takes_the_fixed_port_from_the_one_left_behind() {
    let server = Server::start();
    server.reply("/token", token("m1"));
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = free.local_addr().unwrap().port();
    drop(free);
    let callback = format!("http://localhost:{port}/callback");
    let bench = Bench::new().await;
    let mut events = bench.app.events();
    let draft = draft(&server, oauth(&server, json!({ "redirect_uri": callback })));
    // The app page reloaded midway, so nobody cancels this sign-in any more.
    let left = json!({ "login": "bo-do", "request": draft });
    assert_eq!(bench.call("login.begin", left).await["state"], "waiting");

    let login = begin(&bench, &draft).await;
    assert_eq!(login["state"], "waiting");
    let old = finished(&mut events).await;
    assert_eq!(
        (&old["id"], &old["state"]),
        (&json!("bo-do"), &json!("cancelled"))
    );
    let state = query(login["step"]["url"].as_str().unwrap(), "state");
    let page = visit(&format!(
        "http://127.0.0.1:{port}/callback?code=ma-1&state={state}"
    ));
    assert!(page.contains("Đăng nhập xong"), "{page}");
    assert_eq!(finished(&mut events).await["state"], "done");
}

#[tokio::test(flavor = "multi_thread")]
async fn implicit_hands_the_token_over_without_putting_it_in_an_address() {
    let server = Server::start();
    let bench = Bench::new().await;
    let mut events = bench.app.events();
    let draft = draft(&server, oauth(&server, json!({ "grant_type": "implicit" })));
    let login = begin(&bench, &draft).await;
    let callback = login["step"]["callback"].as_str().unwrap();
    let state = query(login["step"]["url"].as_str().unwrap(), "state");
    let page = visit(callback);
    assert!(page.contains("location.hash"), "{page}");
    let host = callback
        .strip_prefix("http://")
        .unwrap()
        .split('/')
        .next()
        .unwrap();
    let body = format!("access_token=tu-trinh-duyet&state={state}&expires_in=60");
    let page = ask(
        host,
        &format!(
            "POST /callback HTTP/1.1\r\nHost: {host}\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        ),
    );
    assert!(page.contains("Đăng nhập xong"), "{page}");
    assert_eq!(finished(&mut events).await["state"], "done");
    bench.send(draft).await;
    let last = server.requests().pop().unwrap();
    assert_eq!(last.header("authorization"), Some("Bearer tu-trinh-duyet"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_code_is_polled_until_the_user_is_done() {
    let server = Server::start();
    let code = json!({ "device_code": "ma-kin-1", "user_code": "ABCD-1234",
        "verification_uri": server.url("/may"), "expires_in": 60, "interval": 1 });
    server.reply("/device", Reply::json(&code));
    let pending = json!({ "error": "authorization_pending" });
    server.reply("/token", Reply::json(&pending).status(400));
    server.reply("/token", token("m3"));
    let bench = Bench::new().await;
    let mut events = bench.app.events();
    let auth = json!({ "grant_type": "device_code", "deviceAuthUrl": server.url("/device") });
    let login = begin(&bench, &draft(&server, oauth(&server, auth))).await;
    assert_eq!(login["step"]["code"], "ABCD-1234");
    assert_eq!(finished(&mut events).await["state"], "done");
    assert_eq!(asked(&server, "/token").len(), 2);
    let console = bench.call("console.list", json!({})).await;
    let tokens = console.as_array().unwrap().iter();
    let polls = tokens.filter(|line| line["body"]["hops"][0]["url"] == server.url("/token"));
    assert_eq!(polls.count(), 1, "an unfinished poll records nothing");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_kind_without_a_person_is_fetched_by_sending_and_can_be_renewed_from_the_list() {
    let server = Server::start();
    server.reply("/token", token("m4"));
    server.reply("/token", token("m5"));
    let bench = Bench::new().await;
    let shop = json!({ "kind": "collection", "name": "Cửa hàng", "auth":
        oauth(&server, json!({ "grant_type": "client_credentials", "clientSecret": "{{khoa}}" })),
        "variables": [{ "name": "khoa", "secret": true }] });
    let shop = bench.add(None, shop).await;
    let missing = bench
        .call(
            "token.status",
            json!({ "request": { "doc": { "name": "", "url": "" }, "parent": shop } }),
        )
        .await;
    assert_eq!(
        missing["missing"],
        json!([]),
        "a declared variable is not missing"
    );
    let set = json!({ "scope": shop, "name": "khoa", "value": "kh0a-that", "secret": true });
    bench.call("variables.set", set).await;
    let doc = json!({ "name": "Đơn", "method": "GET", "url": server.url("/don") });
    let sent = bench.send(json!({ "doc": doc, "parent": shop })).await;
    assert_eq!(sent["state"], "answered");
    let list = bench.call("token.list", json!({})).await;
    assert_eq!(list[0]["canRefresh"], true);
    let id = list[0]["id"].as_str().unwrap();
    let renewed = bench.call("token.refresh", json!({ "id": id })).await;
    assert_eq!(renewed["id"], id);
    let values = bench.call("token.reveal", json!({ "id": id })).await;
    assert_eq!(values["access"], "m5");
    let forms = asked(&server, "/token");
    assert!(forms[1].contains("refresh_token=lam-moi-m4"), "{forms:?}");
    bench.call("token.remove", json!({ "ids": [id] })).await;
    assert_eq!(bench.call("token.list", json!({})).await, json!([]));
    let history = bench.call("history.list", json!({})).await.to_string();
    for secret in ["m4", "m5", "kh0a-that"] {
        assert!(
            !bench.files().contains(secret) && !history.contains(secret),
            "{secret}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn two_accounts_are_kept_and_the_chosen_one_is_sent() {
    let server = Server::start();
    let bench = Bench::new().await;
    let draft = draft(
        &server,
        oauth(
            &server,
            json!({ "grant_type": "device_code", "deviceAuthUrl": server.url("/device") }),
        ),
    );
    let code = json!({ "device_code": "ma-kin-2", "user_code": "ABCD",
        "verification_uri": server.url("/may"), "expires_in": 60, "interval": 1 });
    server.reply("/device", Reply::json(&code));
    let mut events = bench.app.events();
    for value in ["cua-an", "cua-binh"] {
        server.reply("/token", token(value));
        begin(&bench, &draft).await;
        finished(&mut events).await;
    }
    let list = bench.call("token.list", json!({})).await;
    assert_eq!(list.as_array().unwrap().len(), 2);
    assert_eq!(
        (&list[0]["active"], &list[1]["active"]),
        (&json!(true), &json!(false))
    );
    bench
        .call("token.use", json!({ "id": list[1]["id"] }))
        .await;
    bench.send(draft).await;
    let last = server.requests().pop().unwrap();
    assert_eq!(last.header("authorization"), Some("Bearer cua-an"));
}

#[tokio::test(flavor = "multi_thread")]
async fn switching_accounts_while_one_is_being_renewed_loses_neither() {
    let server = Server::start();
    let bench = Bench::new().await;
    let auth = json!({ "grant_type": "device_code", "deviceAuthUrl": server.url("/device") });
    let draft = draft(&server, oauth(&server, auth));
    let code = json!({ "device_code": "ma-kin-4", "user_code": "ABCD",
        "verification_uri": server.url("/may"), "expires_in": 60, "interval": 1 });
    server.reply("/device", Reply::json(&code));
    let mut events = bench.app.events();
    // Bình's token is about to expire, so the send to the app must refresh it.
    let short =
        json!({ "access_token": "cua-binh", "refresh_token": "lam-moi-cua-binh", "expires_in": 5 });
    for reply in [token("cua-an"), Reply::json(&short)] {
        server.reply("/token", reply);
        begin(&bench, &draft).await;
        finished(&mut events).await;
    }
    let list = bench.call("token.list", json!({})).await;
    let (binh, an) = (&list[0]["id"], &list[1]["id"]);
    server.reply(
        "/token",
        token("binh-moi").delay(Duration::from_millis(600)),
    );
    let choose = async {
        tokio::time::sleep(Duration::from_millis(200)).await;
        bench.call("token.use", json!({ "id": an })).await;
    };
    let (sent, ()) = tokio::join!(bench.send(draft.clone()), choose);
    assert_eq!(sent["state"], "answered");
    let value = async |id: &Value| bench.call("token.reveal", json!({ "id": id })).await;
    assert_eq!(value(an).await["access"], "cua-an");
    assert_eq!(value(binh).await["refresh"], "lam-moi-binh-moi");
    bench.send(draft).await;
    let last = server.requests().pop().unwrap();
    assert_eq!(last.header("authorization"), Some("Bearer cua-an"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_token_of_the_app_itself_replaces_the_one_before() {
    let server = Server::start();
    let bench = Bench::new().await;
    // Postman files often carry fields of other grant types, with variables nobody sets.
    let extra = json!({ "grant_type": "client_credentials", "authUrl": "{{trang}}", "username": "{{ai}}",
        "authRequestParams": [{ "key": "a", "value": "{{b}}" }] });
    let draft = draft(&server, oauth(&server, extra));
    let status = bench
        .call("token.status", json!({ "request": draft }))
        .await;
    assert_eq!(status["missing"], json!([]));
    for value in ["m6", "m7"] {
        server.reply("/token", token(value));
        assert_eq!(begin(&bench, &draft).await["state"], "done");
    }
    let list = bench.call("token.list", json!({})).await;
    assert_eq!(list.as_array().unwrap().len(), 1, "{list}");
    let values = json!({ "id": list[0]["id"] });
    assert_eq!(bench.call("token.reveal", values).await["access"], "m7");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_saved_request_elsewhere_can_be_the_login() {
    let server = Server::start();
    let answer = json!({ "data": { "token": "phien-1", "het": 3600 }, "ten": "An" });
    server.reply(
        "/vao",
        Reply::json(&answer).header("Set-Cookie", "sid=kin; Path=/"),
    );
    let bench = Bench::new().await;
    let accounts = bench
        .add(None, json!({ "kind": "collection", "name": "Tài khoản" }))
        .await;
    let mut login = request("Đăng nhập", server.url("/vao"));
    login["method"] = "POST".into();
    let login = bench.add(Some(&accounts), login).await;

    let sample = bench
        .call("login.sample", json!({ "request": login }))
        .await;
    assert_eq!(sample["status"], 200);
    assert_eq!(sample["body"]["data"]["het"], 3600);
    assert_eq!(sample["cookies"][0]["name"], "sid");
    assert!(!sample.to_string().contains("phien-1"), "{sample}");
    assert!(!sample.to_string().contains("kin"), "{sample}");

    let auth = json!({ "type": "loginRequest", "request": login, "path": "$.data.token",
        "lifetime": "field", "expiresPath": "$.data.het" });
    let draft = draft(&server, auth);
    for _ in 0..2 {
        assert_eq!(bench.send(draft.clone()).await["state"], "answered");
    }
    assert_eq!(server.trail(), "/vao /vao /don /don");
    let last = server.requests().pop().unwrap();
    assert_eq!(last.header("authorization"), Some("Bearer phien-1"));
    let status = bench
        .call("token.status", json!({ "request": draft }))
        .await;
    assert_eq!(status["tokens"][0]["from"]["request"], login);
    let history = bench.call("history.list", json!({})).await;
    assert_eq!(
        history["entries"]
            .as_array()
            .or(history.as_array())
            .unwrap()
            .len(),
        2
    );
    assert!(!bench.files().contains("phien-1"));
}

#[tokio::test(flavor = "multi_thread")]
async fn status_names_what_is_missing_and_never_asks_the_provider() {
    let server = Server::start();
    let bench = Bench::new().await;
    let auth = oauth(
        &server,
        json!({ "grant_type": "client_credentials", "clientId": "{{id app}}" }),
    );
    let draft = draft(&server, auth);
    let status = bench
        .call("token.status", json!({ "request": draft }))
        .await;
    assert_eq!(status["missing"], json!(["id app"]));
    let error = bench
        .fails("login.begin", json!({ "login": "a", "request": draft }))
        .await;
    assert!(
        error.message.contains("variables without a value: id app"),
        "{}",
        error.message
    );
    let empty = json!({ "doc": { "name": "", "url": "", "auth": { "type": "oauth2", "grant_type": "implicit" } } });
    let status = bench
        .call("token.status", json!({ "request": empty }))
        .await;
    assert_eq!(status["problem"], "chưa điền địa chỉ đăng nhập");
    bench.call("request.preview", draft).await;
    assert_eq!(server.trail(), "");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_provider_fills_its_own_addresses() {
    let server = Server::start();
    let known = json!({ "authorization_endpoint": "https://a.vn/dang-nhap", "token_endpoint": "https://a.vn/token",
        "scopes_supported": ["openid", "đọc"], "token_endpoint_auth_methods_supported": ["client_secret_post"] });
    server.reply("/.well-known/openid-configuration", Reply::json(&known));
    let bench = Bench::new().await;
    let request = json!({ "doc": { "name": "", "url": "" } });
    let found = bench
        .call(
            "token.discover",
            json!({ "request": request, "address": server.url("/") }),
        )
        .await;
    assert_eq!(found["authUrl"], "https://a.vn/dang-nhap");
    assert_eq!(found["wantsClientInBody"], true);
    let error = bench
        .fails(
            "token.discover",
            json!({ "request": request, "address": "{{chưa có}}" }),
        )
        .await;
    assert!(!error.message.is_empty());
}
