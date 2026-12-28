//! The body and headers of an example take data from the call, variables and generator functions.

mod support;

use s1post_store::ExampleDoc;
use serde_json::{Value, json};
use support::{Shop, example, header, reply, request, text_of};

fn saying(body: &str) -> Shop {
    let mut saved: ExampleDoc = example("e", 200, body);
    saved.response.headers = vec![header("X-Echo", "{{$headers 'X-In'}}")];
    Shop::new(vec![request("POST", "/u/:id/{{tail}}", vec![saved])])
}

async fn render(shop: &Shop, target: &str, headers: &[(&str, &str)], body: &str) -> String {
    text_of(&reply(shop, target, headers, body).await)
}

#[tokio::test]
async fn the_call_can_be_echoed_back() {
    let shop = saying(
        r#"{{$body 'a.0.name'}}|{{$body "x\.y"}}|{{$body 'nope' 'mặc định'}}|{{$queryParams 'q'}}|{{$pathSegments '1'}}|{{id}}|{{tail}}"#,
    );
    let body = r#"{"a":[{"name":"An"}],"x.y":9007199254740993}"#;
    let text = render(&shop, "POST /u/42/z?q=t%C3%ACm+ki%E1%BA%BFm", &[], body).await;
    assert_eq!(text, "An|9007199254740993|mặc định|tìm kiếm|42|42|z");
    let multi = reply(&shop, "POST /u/1/z", &[("x-in", "a"), ("x-in", "b")], "{}").await;
    let echoed = multi.headers.iter().find(|(name, _)| name == "X-Echo");
    assert_eq!(echoed.unwrap().1, r#"["a","b"]"#);
}

#[tokio::test]
async fn forms_and_multipart_bodies_are_read_by_field_name() {
    let shop = saying("{{$body 'ten'}}-{{$body 'tag'}}");
    let form = [("content-type", "application/x-www-form-urlencoded")];
    let text = render(&shop, "POST /u/1/z", &form, "ten=L%C3%AA+An&tag=1&tag=2").await;
    assert_eq!(text, r#"Lê An-["1","2"]"#);
    let kind = [("content-type", "multipart/form-data; boundary=XX")];
    let parts = "--XX\r\nContent-Disposition: form-data; name=\"ten\"\r\n\r\nBình\r\n--XX\r\nContent-Disposition: form-data; name=\"tag\"; filename=\"a.png\"\r\n\r\n...\r\n--XX--\r\n";
    assert_eq!(
        render(&shop, "POST /u/1/z", &kind, parts).await,
        "Bình-a.png"
    );
}

#[tokio::test]
async fn text_that_arrives_is_never_read_as_a_template() {
    let shop = saying("{{$body 'a'}} {{$body}} {{matKhau}}").variables(&[("matKhau", "bi-mat")]);
    let body = r#"{"a":"{{matKhau}} {{$guid}}"}"#;
    let text = render(&shop, "POST /u/1/z", &[], body).await;
    assert_eq!(text, format!("{{{{matKhau}}}} {{{{$guid}}}} {body} bi-mat"));
}

#[tokio::test]
async fn an_unreadable_body_keeps_the_template_and_says_so() {
    let shop = saying("{{$body 'a'}}");
    let answered = reply(&shop, "POST /u/1/z", &[], "không phải json").await;
    assert_eq!(text_of(&answered), "{{$body 'a'}}");
    let notes = &answered.why.notes;
    assert!(
        notes.iter().any(|note| note.contains("$body 'a'")),
        "{notes:?}"
    );
}

#[tokio::test]
async fn variables_work_but_secrets_never_leave() {
    let shop = saying("{{host}} {{token}} {{khoa}} {{vault:x}} {{env:HOME}}")
        .variables(&[
            ("host", "{{ten}}.vn"),
            ("ten", "cua-hang"),
            ("khoa", "{{vault:khoa}}"),
        ])
        .secret("token", "sk-rat-bi-mat");
    let answered = reply(&shop, "POST /u/1/z", &[], "").await;
    assert_eq!(
        text_of(&answered),
        "cua-hang.vn {{token}} {{khoa}} {{vault:x}} {{env:HOME}}"
    );
    assert!(shop.plan().warnings()[0].contains("uses the secret variable token"));
}

#[tokio::test]
async fn every_dynamic_place_gets_its_own_value() {
    let shop = saying(r#"["{{$guid}}","{{$guid}}"]"#);
    let text = render(&shop, "POST /u/1/z", &[], "").await;
    let values: Value = serde_json::from_str(&text).unwrap();
    assert_ne!(values[0], values[1]);
    assert_eq!(values[0].as_str().unwrap().len(), 36);
}

#[tokio::test]
async fn headers_of_the_saved_response_are_adjusted_to_the_new_body() {
    let mut saved = example("e", 200, r#"{"ok":true}"#);
    saved.response.headers = vec![
        header("Content-Length", "999"),
        header("Content-Encoding", "gzip"),
        header("Content-Type", "application/json; charset=latin1"),
        header("Bad Header", "x"),
    ];
    let mut bare = example("f", 200, "[1]");
    bare.response.language = "json".into();
    let mut empty = example("g", 204, "bỏ đi");
    empty.response.headers = vec![];
    let shop = Shop::new(vec![
        request("GET", "/a", vec![saved]),
        request("GET", "/b", vec![bare]),
        request("GET", "/c", vec![empty]),
        request("GET", "/d", vec![example("h", 101, "")]),
    ]);
    let answered = reply(&shop, "GET /a", &[], "").await;
    assert_eq!(
        answered.headers,
        [(
            "Content-Type".to_owned(),
            "application/json; charset=utf-8".to_owned()
        )]
    );
    assert!(answered.why.notes[0].contains("Bad Header"));
    let answered = reply(&shop, "GET /b", &[], "").await;
    assert_eq!(answered.headers[0].1, "application/json; charset=utf-8");
    let answered = reply(&shop, "GET /c", &[], "").await;
    assert_eq!((answered.status, text_of(&answered)), (204, String::new()));
    let answered = reply(&shop, "GET /d", &[], "").await;
    assert_eq!(answered.status, 500);
    let body: Value = serde_json::from_str(&text_of(&answered)).unwrap();
    assert_eq!(body["error"]["name"], json!("mockExampleError"));
}

#[tokio::test]
async fn path_segments_read_the_same_as_named_ones() {
    let shop = saying("{{$pathSegments '1'}}|{{id}}");
    let text = render(&shop, "POST /u/Nguy%E1%BB%85n%20An/z", &[], "").await;
    assert_eq!(text, "Nguyễn An|Nguyễn An");
}

/// Text sent with quotes or line breaks, copied straight between two quotes, would break the JSON.
#[tokio::test]
async fn text_put_inside_a_json_string_keeps_the_json_readable() {
    let shop = saying(
        r#"{"ten": "{{$body 'ten'}}", "ca": {{$body}}, "chep": "{{$body}}", "ma": "{{id}}", "mo\"": "{{$body 'nope' "x"}}", "giu": "{{la}}"}"#,
    );
    let body = "{\"ten\":\"An \\\"Tí\\\"\\n{{la}} \\\\ 🌷\"}";
    let text = render(&shop, "POST /u/a%22b/z", &[], body).await;
    let value: Value =
        serde_json::from_str(&text).unwrap_or_else(|error| panic!("{error}: {text}"));
    assert_eq!(value["ten"], "An \"Tí\"\n{{la}} \\ 🌷");
    assert_eq!(value["ca"]["ten"], value["ten"]);
    assert_eq!(value["chep"], body);
    assert_eq!(value["ma"], "a\"b");
    assert_eq!(value["giu"], "{{la}}");
    // What is not JSON keeps the sent text as it is.
    let plain = saying("ten: \"{{$body 'ten'}}\"");
    let text = render(&plain, "POST /u/1/z", &[], r#"{"ten":"a\"b"}"#).await;
    assert_eq!(text, "ten: \"a\"b\"");
}
