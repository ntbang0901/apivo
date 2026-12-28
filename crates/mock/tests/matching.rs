//! Which example is picked, and why.

mod support;

use s1post_store::{BodyDoc, BodyKind, ExampleRequest, Field};
use serde_json::{Value, json};
use support::{Shop, example, got, header, reply, request, score, text_of};

fn orders() -> Shop {
    Shop::new(vec![
        request("GET", "{{baseUrl}}/orders", vec![example("ds", 200, "[]")]),
        request(
            "GET",
            "{{baseUrl}}/orders/:id",
            vec![example("mot", 200, "1")],
        ),
        request(
            "GET",
            "{{baseUrl}}/orders/stats",
            vec![example("tk", 200, "tk")],
        ),
        request("GET", "{{baseUrl}}/users/123", vec![example("u", 200, "u")]),
        request(
            "GET",
            "{{baseUrl}}/files/{{ten}}.json",
            vec![example("f", 200, "f")],
        ),
        request(
            "POST",
            "{{baseUrl}}/orders",
            vec![example("tao", 201, "tạo")],
        ),
    ])
}

#[tokio::test]
async fn each_kind_of_path_difference_costs_points() {
    let shop = orders();
    for (line, expected) in [
        ("GET /orders", 110),
        ("GET /orders/", 105),
        ("GET /Orders", 100),
        // The `:id` segment has no recorded value.
        ("GET /orders/77", 90),
        ("GET /users/456", 89),
        ("GET /users/456/", 85),
        ("GET /files/a.json", 90),
    ] {
        assert_eq!(score(&shop, line).await, Some(expected), "{line}");
    }
    // A literal path wins over a path with a placeholder.
    assert_eq!(got(&shop, "GET /orders/stats").await, (200, "tk".into()));
    assert_eq!(got(&shop, "POST /orders").await, (201, "tạo".into()));
}

#[tokio::test]
async fn a_path_that_matches_nothing_says_what_is_closest() {
    let shop = orders();
    let (status, body) = got(&shop, "GET /ordres").await;
    let body: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(status, 404);
    assert_eq!(body["error"]["name"], "mockRequestNotFoundError");
    assert_eq!(body["error"]["message"], "no example matches GET /ordres");
    assert_eq!(body["error"]["nearest"][0]["path"], "/orders");
    assert_eq!(
        body["error"]["nearest"][0]["why"],
        "the segment \"ordres\" is not \"orders\""
    );
    assert_eq!(body["error"]["nearest"].as_array().unwrap().len(), 3);
    let (_, body) = got(&shop, "DELETE /orders").await;
    assert!(body.contains("the method is GET"), "{body}");
    assert!(body.contains(r#""method":"GET""#), "{body}");
    let lost = reply(&shop, "GET /ordres", &[], "").await;
    assert_eq!(
        lost.why.note.as_deref(),
        Some("closest is GET /orders, the segment \"ordres\" is not \"orders\"")
    );
}

#[tokio::test]
async fn an_address_without_examples_is_named_as_such() {
    let shop = Shop::new(vec![request("GET", "{{baseUrl}}/trong", vec![])]);
    let (status, body) = got(&shop, "GET /trong").await;
    assert_eq!(status, 404);
    assert!(body.contains("has no examples yet"), "{body}");
    assert_eq!(shop.plan().endpoints()[0].path, "/trong");

    // Another address has examples, yet the log still says what to do instead of pointing there.
    let shop = Shop::new(vec![
        request("GET", "{{baseUrl}}/co", vec![example("x", 200, "x")]),
        request("POST", "{{baseUrl}}/trong", vec![]),
    ]);
    let lost = reply(&shop, "POST /trong", &[], "").await;
    assert_eq!(
        lost.why.note.as_deref(),
        Some("POST /trong is in the collection, but this request has no examples yet")
    );
}

#[tokio::test]
async fn a_prefix_kept_in_the_base_address_matches_both_ways() {
    let shop = Shop::new(vec![request(
        "GET",
        "{{baseUrl}}/a",
        vec![example("x", 200, "x")],
    )])
    .variables(&[("baseUrl", "https://api.vn/v2")]);
    assert_eq!(got(&shop, "GET /a").await.0, 200);
    assert_eq!(got(&shop, "GET /v2/a").await.0, 200);
    assert_eq!(got(&shop, "GET /v3/a").await.0, 404);
}

#[tokio::test]
async fn a_small_typo_matches_only_when_allowed() {
    let mut shop = orders();
    assert_eq!(got(&shop, "GET /orderss").await.0, 404);
    shop.set(|mock| mock.matching.loose = true);
    assert_eq!(score(&shop, "GET /orderss").await, Some(80));
}

#[tokio::test]
async fn query_parameters_pick_among_examples_of_one_request() {
    let with = |id: &str, params: &[(&str, &str)]| {
        let mut saved = example(id, 200, id);
        saved.request = Some(ExampleRequest {
            method: "GET".into(),
            url: "{{baseUrl}}/orders".into(),
            params: params.iter().map(|(a, b)| Field::new(*a, *b)).collect(),
            ..ExampleRequest::default()
        });
        saved
    };
    let shop = Shop::new(vec![request(
        "GET",
        "{{baseUrl}}/orders",
        vec![
            with("a", &[("status", "new"), ("page", "1")]),
            with("b", &[("status", "done")]),
            with("c", &[("status", "{{bat_ky}}")]),
        ],
    )]);
    assert_eq!(got(&shop, "GET /orders?status=done").await.1, "b");
    assert_eq!(got(&shop, "GET /orders?page=1&status=new").await.1, "a");
    assert_eq!(got(&shop, "GET /orders?status=xyz").await.1, "c");
    let lost = reply(&shop, "GET /orders?page=2", &[], "").await;
    let why: Vec<_> = lost
        .why
        .candidates
        .iter()
        .flat_map(|one| &one.why)
        .collect();
    assert!(
        why.iter().any(|one| *one == "parameter status is missing"),
        "{why:?}"
    );
}

#[tokio::test]
async fn equal_scores_prefer_the_successful_example_then_the_id() {
    let shop = Shop::new(vec![request(
        "GET",
        "/a",
        vec![
            example("z", 500, "z"),
            example("m", 200, "m"),
            example("b", 404, "b"),
        ],
    )]);
    assert_eq!(got(&shop, "GET /a").await, (200, "m".into()));
}

#[tokio::test]
async fn request_headers_name_the_example_to_return() {
    let mut named = example("e-1", 200, "một");
    named.name = "Đơn đã hủy 🚫".into();
    let shop = Shop::new(vec![request(
        "GET",
        "/a",
        vec![named, example("e-2", 409, "hai")],
    )]);
    let by = |name: &'static str, value: &'static str| {
        let shop = &shop;
        async move {
            let reply = reply(shop, "GET /a", &[(name, value)], "").await;
            (reply.status, text_of(&reply))
        }
    };
    assert_eq!(by("x-mock-response-code", "409").await.1, "hai");
    assert_eq!(by("x-mock-response-id", "e-2").await.1, "hai");
    assert_eq!(by("x-mock-response-id", "1234-e-2").await.1, "hai");
    assert_eq!(by("x-mock-response-name", "Đơn đã hủy 🚫").await.1, "một");
    for (name, value) in [
        ("x-mock-response-id", "e-9"),
        ("x-mock-response-name", "không có"),
        ("x-mock-response-code", "418"),
    ] {
        assert_eq!(by(name, value).await.0, 404, "{name}");
    }
}

#[tokio::test]
async fn headers_and_body_count_when_asked_to() {
    let with = |id: &str, plan: &str, body: &str| {
        let mut saved = example(id, 200, id);
        saved.request = Some(ExampleRequest {
            method: "POST".into(),
            url: "/a".into(),
            headers: vec![header("X-Plan", plan)],
            body: BodyDoc {
                kind: BodyKind::Json,
                text: body.into(),
                ..BodyDoc::default()
            },
            ..ExampleRequest::default()
        });
        saved
    };
    let mut shop = Shop::new(vec![request(
        "POST",
        "/a",
        vec![
            with("a", "free", r#"{"n": 1, "id": "{{ma}}"}"#),
            with("b", "pro", r#"{"n": 9007199254740993}"#),
        ],
    )]);
    let send = |headers: &'static [(&str, &str)], body: &'static str| {
        let shop = &shop;
        async move {
            let reply = reply(shop, "POST /a", headers, body).await;
            (reply.status, text_of(&reply))
        }
    };
    // An equal body scores extra even when not required, compared by value rather than text.
    assert_eq!(send(&[], r#"{"id":"x","n":1.0}"#).await.1, "a");
    assert_eq!(send(&[], r#"{"n":9007199254740993}"#).await.1, "b");
    // Large numbers differing by one are still different.
    assert_eq!(
        send(
            &[("x-mock-match-request-body", "true")],
            r#"{"n":9007199254740992}"#
        )
        .await
        .0,
        404
    );
    assert_eq!(
        send(
            &[
                ("x-mock-match-request-headers", "x-plan"),
                ("X-Plan", "PRO")
            ],
            ""
        )
        .await
        .1,
        "b"
    );
    shop.set(|mock| mock.matching.headers = vec!["X-Plan".into()]);
    let reply = reply(&shop, "POST /a", &[], "").await;
    assert_eq!(reply.status, 404);
}

#[tokio::test]
async fn graphql_calls_are_told_apart_by_query_and_variables() {
    let with = |id: &str, query: &str, variables: &str| {
        let mut saved = example(id, 200, id);
        saved.request = Some(ExampleRequest {
            method: "POST".into(),
            url: "/graphql".into(),
            body: BodyDoc {
                kind: BodyKind::GraphQl,
                query: query.into(),
                variables: variables.into(),
                ..BodyDoc::default()
            },
            ..ExampleRequest::default()
        });
        saved
    };
    let shop = Shop::new(vec![request(
        "POST",
        "/graphql",
        vec![
            with(
                "don",
                "query {\n  order(id: $id) { total }\n}",
                r#"{"id": 1}"#,
            ),
            with("don2", "query { order(id: $id) { total } }", r#"{"id": 2}"#),
            with("khach", "query { user { name } }", ""),
        ],
    )]);
    let ask = |query: &str, id: u32| {
        let body = json!({"query": query, "variables": {"id": id}}).to_string();
        let shop = &shop;
        async move { text_of(&reply(shop, "POST /graphql", &[], &body).await) }
    };
    assert_eq!(ask("query{order(id:$id){total}}", 2).await, "don2");
    assert_eq!(ask("query { order(id: $id) { total } }", 1).await, "don");
    assert_eq!(ask("query { user {\n name \n} }", 5).await, "khach");
}

#[tokio::test]
async fn head_uses_the_get_example_without_its_body() {
    let shop = orders();
    let reply = reply(&shop, "HEAD /orders", &[], "").await;
    assert_eq!((reply.status, text_of(&reply)), (200, String::new()));
}

#[tokio::test]
async fn two_thousand_examples_are_searched_quickly() {
    let requests = (0..200)
        .map(|at| {
            let examples = (0..10).map(|n| example(&format!("e{at}-{n}"), 200, "{}"));
            request(
                "GET",
                &format!("{{{{baseUrl}}}}/r{at}/:id/items"),
                examples.collect(),
            )
        })
        .collect();
    let shop = Shop::new(requests);
    let plan = std::sync::Arc::new(shop.plan());
    let examples = s1post_mock::Examples(plan);
    let call = support::call("GET /r150/9/items?a=1", &[], "");
    let started = std::time::Instant::now();
    for _ in 0..20 {
        let ask = s1post_mock::Ask::default();
        assert_eq!(
            s1post_mock::Answer::answer(&examples, &call, &ask)
                .await
                .status,
            200
        );
    }
    let each = started.elapsed() / 20;
    // A debug build on a busy machine is many times slower than a release; only catch probing that is clearly slow.
    assert!(each.as_millis() < 500, "{each:?}");
}

/// Pinning `/orders/:id` must not take over `/orders/stats`, which is another request.
#[tokio::test]
async fn a_pinned_example_answers_only_for_its_own_request() {
    let mut open = request("GET", "/orders/:id", vec![example("mot", 200, "1")]);
    open.examples.push(example("het", 409, "hết"));
    let mut shop = Shop::new(vec![
        open,
        request("GET", "/orders/stats", vec![example("tk", 200, "tk")]),
    ]);
    let pinned = shop.plan().endpoints()[0].request.clone();
    shop.set(|mock| {
        mock.scenarios[0].pins = [(pinned, "het".to_owned())].into();
    });
    assert_eq!(got(&shop, "GET /orders/7").await, (409, "hết".into()));
    assert_eq!(got(&shop, "GET /orders/stats").await, (200, "tk".into()));
}

#[tokio::test]
async fn a_variable_stands_for_only_its_part_of_the_text() {
    let shop = orders();
    assert_eq!(got(&shop, "GET /files/bao-cao.json").await.0, 200);
    assert_eq!(got(&shop, "GET /files/bao-cao.pdf").await.0, 404);
    assert_eq!(got(&shop, "GET /files/.json").await.0, 404);

    let mut saved = example("a", 200, "a");
    saved.request = Some(ExampleRequest {
        method: "POST".into(),
        url: "/a".into(),
        params: vec![Field::new("loc", "tu-{{ngay}}")],
        headers: vec![header("Authorization", "Bearer {{token}}")],
        body: BodyDoc {
            kind: BodyKind::Json,
            text: r#"{"ma": "DH-{{so}}", "gia": {{gia}}}"#.into(),
            ..BodyDoc::default()
        },
        ..ExampleRequest::default()
    });
    let mut shop = Shop::new(vec![request("POST", "/a", vec![saved])]).secret("token", "x");
    shop.set(|mock| {
        mock.matching.headers = vec!["Authorization".into()];
        mock.matching.body = true;
    });
    let ask = |target: &'static str, login: &'static str, body: &'static str| {
        let shop = &shop;
        async move { reply(shop, target, &[("authorization", login)], body).await }
    };
    let body = r#"{"ma":"DH-12","gia":9.5}"#;
    let found = ask("POST /a?loc=tu-thu-hai", "Bearer abc", body).await;
    assert_eq!(
        (found.status, found.why.score),
        (200, Some(110)),
        "{:?}",
        found.why
    );
    assert_eq!(ask("POST /a", "Basic abc", body).await.status, 404);
    assert_eq!(
        ask("POST /a", "Bearer abc", r#"{"ma":"SP-1","gia":1}"#)
            .await
            .status,
        404
    );
}

#[tokio::test]
async fn a_status_no_example_has_is_named() {
    let shop = orders();
    let lost = reply(&shop, "GET /orders", &[("x-mock-response-code", "418")], "").await;
    let note = lost.why.note.unwrap();
    assert!(note.contains("418"), "{note}");
}
