//! Sending to a mock while the URL keeps the real address.

mod common;

use std::sync::Arc;

use common::*;
use s1post_http::{Detour, ProxyOverride, ProxyRule, SendOptions};

async fn answering() -> Server {
    server(|mut conn| async move {
        while conn.request().await.is_some() {
            conn.send(OK).await;
        }
    })
    .await
}

fn detour(tls: bool, host: &str, port: u16, base: &str, to: &Server) -> Detour {
    Detour {
        tls,
        host: host.into(),
        port,
        base: base.into(),
        to: to.addr,
        name: format!("mock {base}"),
    }
}

async fn fetch(options: &SendOptions, address: &str) -> s1post_core::Exchange {
    send_with(&client(), get(address), options).await.unwrap()
}

#[tokio::test]
async fn a_request_under_the_base_address_goes_to_the_mock_instead() {
    let mock = answering().await;
    let mut options = options();
    options.detours = vec![detour(true, "api.khong-co-that.vn", 443, "/api", &mock)];
    let exchange = fetch(&options, "https://API.khong-co-that.vn/api/don/7?moi=1").await;
    let hop = exchange.hops().next().unwrap();
    // The report still records the real address, and says this exchange went to the mock.
    assert_eq!(hop.request.url.host.to_lowercase(), "api.khong-co-that.vn");
    assert_eq!(hop.request.url.path, "/api/don/7");
    let connection = hop.connection.as_ref().unwrap();
    assert_eq!(connection.mock.as_deref(), Some("mock /api"));
    assert!(connection.tls.is_none());
    let received = mock.requests();
    assert_eq!(received[0].line(), "GET /don/7?moi=1 HTTP/1.1");
    assert_eq!(
        received[0].header("Host").as_deref(),
        Some("API.khong-co-that.vn")
    );
}

#[tokio::test]
async fn only_whole_path_segments_match_and_the_longer_base_wins() {
    let (real, outer, inner) = (answering().await, answering().await, answering().await);
    let port = real.addr.port();
    let mut options = options();
    options.detours = vec![
        detour(false, "127.0.0.1", port, "/api", &outer),
        detour(false, "127.0.0.1", port, "/api/v2", &inner),
    ];
    for path in ["/api/v2/a", "/api/b", "/api", "/apix", "/khac"] {
        fetch(&options, &real.url(path)).await;
    }
    let lines = |server: &Server| {
        let requests = server.requests();
        requests.iter().map(Received::line).collect::<Vec<_>>()
    };
    assert_eq!(lines(&inner), ["GET /a HTTP/1.1"]);
    assert_eq!(lines(&outer), ["GET /b HTTP/1.1", "GET / HTTP/1.1"]);
    assert_eq!(lines(&real), ["GET /apix HTTP/1.1", "GET /khac HTTP/1.1"]);
}

#[tokio::test]
async fn a_proxy_of_its_own_stands_aside_for_the_mock() {
    let (mock, proxy) = (answering().await, answering().await);
    let rule = ProxyRule::parse(&proxy.url("")).unwrap();
    let mut options = options();
    options.proxy = Some(ProxyOverride::Via(Arc::new(rule)));
    options.detours = vec![detour(false, "api.khong-co-that.vn", 80, "", &mock)];
    let exchange = fetch(&options, "http://api.khong-co-that.vn/don").await;
    let connection = exchange.last().connection.clone().unwrap();
    assert_eq!((connection.proxy, mock.requests().len()), (None, 1));
    assert!(proxy.requests().is_empty());

    fetch(&options, "http://khac.khong-co-that.vn/don").await;
    assert_eq!((mock.requests().len(), proxy.requests().len()), (1, 1));
}
