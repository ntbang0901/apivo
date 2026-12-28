//! gRPC calls through the engine to a real server.

mod support;

use std::{fs, sync::Arc, time::Duration};

use s1post_grpc_call::{NEEDS_TLS, NOT_TLS, WEB_PAGE};
use s1post_http::{CertSource, ClientCert, HttpError, ProxyConfig, ProxyKind, ProxyRule};
use s1post_runner::{ItemOutcome, RunnerConfig, call::Say};
use s1post_testkit::{
    Server,
    grpc::{GrpcServer, GrpcSetup, Reflect},
};
use serde_json::{Value, json};
use support::{Gone, Shop, answer, config, go, grpc, start, view};

fn server(reflect: Reflect) -> GrpcServer {
    GrpcServer::start_with(GrpcSetup {
        reflect,
        ..GrpcSetup::default()
    })
}

fn echo(server: &GrpcServer, message: &str) -> Value {
    grpc(&server.url(), "shop.v1.Orders/Echo", &[message])
}

fn not_sent(outcome: &ItemOutcome) -> &str {
    let ItemOutcome::NotSent(reason) = outcome else {
        panic!("it must be not sent: {outcome:?}");
    };
    reason
}

fn body(outcome: &ItemOutcome) -> Value {
    serde_json::from_slice(&answer(outcome).body).unwrap()
}

#[tokio::test]
async fn unary_call_asks_the_server_for_its_definition_and_sends_only_grpc_headers() {
    let server = GrpcServer::start();
    let shop = Arc::new(Shop::empty());
    let mut call = echo(
        &server,
        r#"{"id": "7", "customerName": "{{who}}", "stamp": [1, 2]}"#,
    );
    call["headers"] = json!([["X-Trace", "abc"], ["grpc-timeout", "1S"]]);
    let outcome = go(config(), shop.clone(), call).await;

    let answer = answer(&outcome);
    assert_eq!(view(&outcome)["code"], 0);
    assert_eq!(view(&outcome)["closedBy"], "server");
    assert_eq!(
        body(&outcome),
        json!({"id": "7", "customer_name": "an", "stamp": "AQI="})
    );
    assert_eq!(answer.headers.get("x-server"), Some("shop"));
    assert_eq!(answer.trailers.get("x-cost"), Some("1"));
    assert!(
        answer.notes[0].contains("grpc-timeout"),
        "{:?}",
        answer.notes
    );
    assert_eq!(shop.kept().len(), 1);
    let calls = server.calls();
    let sent: Vec<&str> = calls
        .last()
        .unwrap()
        .headers
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    let allowed = [
        "x-trace",
        "content-type",
        "te",
        "user-agent",
        "grpc-accept-encoding",
    ];
    assert_eq!(sent, allowed);
}

#[tokio::test]
async fn reflection_falls_back_to_the_old_version_and_explains_a_refusal() {
    let old = server(Reflect::OnlyAlpha);
    let outcome = go(config(), Arc::new(Shop::empty()), echo(&old, "{}")).await;
    assert_eq!(view(&outcome)["code"], 0);

    let off = server(Reflect::Off);
    let outcome = go(config(), Arc::new(Shop::empty()), echo(&off, "{}")).await;
    assert!(not_sent(&outcome).starts_with("the server does not have reflection turned on"));

    let locked = server(Reflect::NeedsLogin);
    let outcome = go(config(), Arc::new(Shop::empty()), echo(&locked, "{}")).await;
    assert!(not_sent(&outcome).starts_with("the server requires authentication"));
    let mut call = echo(&locked, "{}");
    call["auth"] = json!({"type": "bearer", "token": "t"});
    let outcome = go(config(), Arc::new(Shop::empty()), call).await;
    assert_eq!(view(&outcome)["code"], 0);
}

#[tokio::test]
async fn reflection_with_an_editions_file_still_calls_the_other_services() {
    let server = server(Reflect::Editions);
    let outcome = go(config(), Arc::new(Shop::empty()), echo(&server, "{}")).await;
    assert_eq!(view(&outcome)["code"], 0);
    let call = grpc(&server.url(), "next.Later/Do", &["{}"]);
    let outcome = go(config(), Arc::new(Shop::empty()), call).await;
    assert!(not_sent(&outcome).contains("editions"), "{outcome:?}");
}

#[tokio::test]
async fn server_stream_reads_compressed_messages_split_into_single_bytes() {
    let server = GrpcServer::start();
    let mut call = grpc(&server.url(), "shop.v1.Orders/Spread", &[r#"{"cash": 3}"#]);
    call["headers"] = json!([["x-gzip", "1"], ["x-split", "1"]]);
    let outcome = go(config(), Arc::new(Shop::ready()), call).await;
    assert_eq!(view(&outcome)["received"], 3);
    assert_eq!(body(&outcome)[2], json!({"id": "3", "cash": 3}));
}

#[tokio::test]
async fn client_stream_without_a_viewer_sends_every_message_then_finishes() {
    let server = GrpcServer::start();
    let messages = [r#"{"id":"1"}"#, r#"{"id":"2"}"#, r#"{"customerName":"c"}"#];
    let call = grpc(&server.url(), "shop.v1.Orders/Collect", &messages);
    let outcome = go(config(), Arc::new(Shop::ready()), call).await;
    assert_eq!(view(&outcome)["sent"], 3);
    assert_eq!(body(&outcome), json!({"id": "3", "customer_name": "c"}));
    assert!(server.calls()[0].finished);
}

#[tokio::test]
async fn open_stream_takes_messages_one_by_one_until_told_to_finish() {
    let server = GrpcServer::start();
    let call = grpc(&server.url(), "shop.v1.Orders/Chat", &[r#"{"id":"99"}"#]);
    let mut open = start(config(), Arc::new(Shop::ready()), call);
    open.wait_for("opened").await;
    open.say(Say::Message(r#"{"customerName":"{{who}}"}"#.into()));
    open.wait_for("in {").await;
    open.say(Say::Message("{oops".into()));
    open.wait_for("notice message not sent: the message is wrong at line 1")
        .await;
    open.say(Say::Finish);
    let outcome = open.outcome().await;
    let seen = open.seen();
    assert!(
        seen.iter()
            .any(|line| line == "notice You finished sending"),
        "{seen:?}"
    );
    assert_eq!(seen.last().unwrap(), "notice Server closed: 0 OK");
    assert_eq!(
        view(&outcome)["sent"],
        1,
        "prepared messages are not sent on their own"
    );
    assert_eq!(body(&outcome), json!([{"customer_name": "an"}]));
}

#[tokio::test]
async fn cancelling_resets_the_stream_on_the_server() {
    let server = GrpcServer::start();
    let call = grpc(&server.url(), "shop.v1.Orders/Wait", &["{}"]);
    let mut open = start(config(), Arc::new(Shop::ready()), call);
    open.wait_for("answered").await;
    open.stop();
    let outcome = open.outcome().await;
    assert_eq!(view(&outcome)["closedBy"], "you");
    assert_eq!(view(&outcome)["code"], 1);
    for _ in 0..200 {
        if server.calls()[0].cancelled {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the server did not see the call cancelled");
}

#[tokio::test]
async fn deadline_closes_a_silent_stream() {
    let server = GrpcServer::start();
    let mut call = grpc(&server.url(), "shop.v1.Orders/Wait", &["{}"]);
    call["options"] = json!({"deadlineMs": 300});
    let outcome = go(config(), Arc::new(Shop::ready()), call).await;
    assert_eq!(view(&outcome)["code"], 4);
    assert_eq!(view(&outcome)["closedBy"], "deadline");
    assert_eq!(
        view(&outcome)["message"],
        "the deadline passed on the app side"
    );
    assert_eq!(server.calls()[0].header("grpc-timeout"), Some("300m"));
}

#[tokio::test]
async fn error_status_keeps_its_message_and_decodes_every_detail() {
    let server = GrpcServer::start();
    let call = grpc(&server.url(), "shop.v1.Orders/Refuse", &["{}"]);
    let outcome = go(config(), Arc::new(Shop::ready()), call).await;
    let view = view(&outcome);
    assert_eq!(view["code"], 3);
    assert_eq!(view["name"], "INVALID_ARGUMENT");
    assert_eq!(view["message"], "thiếu mã đơn");
    assert_eq!(view["details"][0]["kind"], "google.rpc.BadRequest");
    let bad = view["details"][0]["json"].as_str().unwrap();
    assert!(bad.contains("phải lớn hơn 0"), "{bad}");
    assert_eq!(view["details"][1]["kind"], "google.rpc.ErrorInfo");
}

#[tokio::test]
async fn message_over_the_limit_closes_the_stream() {
    let server = GrpcServer::start();
    let large = format!(r#"{{"customerName": "{}"}}"#, "a".repeat(2 << 20));
    let mut call = echo(&server, &large);
    call["options"] = json!({"maxMessageMb": 1});
    let outcome = go(config(), Arc::new(Shop::ready()), call.clone()).await;
    assert_eq!(view(&outcome)["code"], 8);
    assert_eq!(view(&outcome)["closedBy"], "app");
    call["options"] = json!({"maxMessageMb": 0});
    let outcome = go(config(), Arc::new(Shop::ready()), call).await;
    assert_eq!(view(&outcome)["code"], 0);
}

#[tokio::test]
async fn wrong_message_is_reported_with_its_place_and_nothing_is_sent() {
    let server = GrpcServer::start();
    let call = echo(&server, "{\n  \"nope\": 1\n}");
    let outcome = go(config(), Arc::new(Shop::ready()), call).await;
    assert!(
        not_sent(&outcome).starts_with("the message is wrong at line 2"),
        "{outcome:?}"
    );
    assert!(server.calls().is_empty());
}

#[tokio::test]
async fn self_signed_server_is_refused_until_verification_is_off() {
    let server = GrpcServer::start_with(GrpcSetup {
        tls: true,
        ..GrpcSetup::default()
    });
    let outcome = go(config(), Arc::new(Shop::ready()), echo(&server, "{}")).await;
    let ItemOutcome::Failed(error) = &outcome else {
        panic!("it must fail: {outcome:?}");
    };
    assert!(matches!(error.error, HttpError::Tls { .. }), "{error}");
    let mut call = echo(&server, "{}");
    call["verifyTls"] = json!(false);
    let outcome = go(config(), Arc::new(Shop::empty()), call).await;
    assert_eq!(view(&outcome)["code"], 0);
}

#[tokio::test]
async fn server_name_and_client_certificate_reach_the_handshake() {
    let server = GrpcServer::start_with(GrpcSetup {
        tls: true,
        client_certificate: true,
        ..GrpcSetup::default()
    });
    let certificates = server.certificates().unwrap();
    let folder = Gone::new("mtls");
    let [ca, cert, key] = ["ca.pem", "client.pem", "client.key"].map(|name| folder.0.join(name));
    fs::write(&ca, certificates.ca_pem()).unwrap();
    fs::write(&cert, certificates.client_pem()).unwrap();
    fs::write(&key, certificates.client_key_pem()).unwrap();
    let mut call = echo(&server, "{}");
    call["options"] = json!({"serverName": "shop.test"});
    let mut trusting = config();
    trusting.client.extra_ca = vec![ca];
    let outcome = go(trusting.clone(), Arc::new(Shop::ready()), call.clone()).await;
    let ItemOutcome::Failed(error) = &outcome else {
        panic!("it must fail: {outcome:?}");
    };
    assert!(error.to_string().contains("client certificate"), "{error}");

    trusting.client.client_certs = vec![ClientCert {
        matches: vec![],
        source: CertSource::Pem {
            cert,
            key: Some(key),
        },
        passphrase: None,
    }];
    let outcome = go(trusting.clone(), Arc::new(Shop::ready()), call.clone()).await;
    assert_eq!(view(&outcome)["code"], 0);

    call["options"] = json!({"serverName": "other.test"});
    let outcome = go(trusting, Arc::new(Shop::ready()), call).await;
    let ItemOutcome::Failed(error) = &outcome else {
        panic!("it must fail: {outcome:?}");
    };
    assert!(error.to_string().contains("shop.test"), "{error}");
}

#[tokio::test]
async fn wrong_tls_choice_is_named_so_the_user_can_switch() {
    let plain = GrpcServer::start();
    let call = grpc(
        &format!("grpcs://{}", plain.host()),
        "shop.v1.Orders/Echo",
        &["{}"],
    );
    let outcome = go(config(), Arc::new(Shop::ready()), call).await;
    assert_eq!(not_sent(&outcome), NOT_TLS);

    let secure = GrpcServer::start_with(GrpcSetup {
        tls: true,
        ..GrpcSetup::default()
    });
    let call = grpc(
        &format!("grpc://{}", secure.host()),
        "shop.v1.Orders/Echo",
        &["{}"],
    );
    let outcome = go(config(), Arc::new(Shop::ready()), call).await;
    assert_eq!(view(&outcome)["message"], NEEDS_TLS, "{outcome:?}");
    assert_eq!(view(&outcome)["hint"]["kind"], "useTls");
}

#[tokio::test]
async fn address_of_a_web_server_is_named_as_such() {
    let web = Server::start();
    let call = grpc(&web.host(), "shop.v1.Orders/Echo", &["{}"]);
    let outcome = go(config(), Arc::new(Shop::ready()), call.clone()).await;
    let text = format!("{outcome:?}");
    assert!(text.contains(WEB_PAGE), "{text}");
    let outcome = go(config(), Arc::new(Shop::empty()), call).await;
    assert_eq!(not_sent(&outcome), WEB_PAGE);
}

/// Settings for going through an HTTP proxy on this port.
fn proxied(port: u16) -> RunnerConfig {
    let mut config = config();
    config.client.proxy = ProxyConfig {
        rules: vec![ProxyRule {
            matches: vec![],
            bypass: vec![],
            kind: ProxyKind::Http,
            host: "127.0.0.1".into(),
            port,
            username: None,
            password: None,
            tunnel: false,
        }],
        ..ProxyConfig::default()
    };
    config
}

#[tokio::test]
async fn call_goes_through_a_connect_proxy_even_without_tls() {
    let server = GrpcServer::start();
    for (port, tunnels) in [support::proxy(), support::eager_proxy()] {
        let config = proxied(port);
        let outcome = go(config, Arc::new(Shop::ready()), echo(&server, "{}")).await;
        assert_eq!(view(&outcome)["code"], 0);
        assert_eq!(tunnels.lock().unwrap().as_slice(), [server.host()]);
    }
}
