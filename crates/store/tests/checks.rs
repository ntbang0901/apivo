//! Bảng kiểm tra chạy thật bằng engine, và đi qua định dạng của Postman rồi về.

use std::sync::{Arc, Mutex};

use s1post_model::Collection;
use s1post_runner::{Event, FileAccess, Listener, RunOptions, Runner, RunnerConfig};
use s1post_script::TestStatus;
use s1post_store::{
    CheckDoc, CollectionDoc, CompareRules, Doc, ExampleDoc, ExampleResponse, FolderDoc, RequestDoc,
    Tree, check_script, collection_from_model, collection_to_model, describe_check, split_checks,
};
use s1post_testkit::{Reply, Server};
use serde_json::{Value, json};

#[derive(Default)]
struct Seen(Mutex<Vec<String>>);

impl Listener for Seen {
    fn on(&self, event: &Event) {
        let Event::ItemFinished(report) = event else {
            return;
        };
        let mut seen = self.0.lock().unwrap();
        for failure in &report.script_errors {
            seen.push(format!("lỗi script: {}", failure.error));
        }
        for test in &report.tests {
            let name = &test.result.name;
            seen.push(match &test.result.status {
                TestStatus::Passed => format!("+ {name}"),
                TestStatus::Failed(error) => format!("- {name} | {}", error.message),
                TestStatus::Skipped => format!("o {name}"),
            });
        }
    }
}

async fn run(collection: &Collection) -> Vec<String> {
    let seen = Arc::new(Seen::default());
    Runner::new(RunnerConfig::new(FileAccess::new(std::env::temp_dir())))
        .unwrap()
        .run(collection, RunOptions::default(), seen.clone())
        .await
        .unwrap();
    std::mem::take(&mut *seen.0.lock().unwrap())
}

fn request(url: &str, checks: Vec<CheckDoc>) -> RequestDoc {
    RequestDoc {
        name: "Xem".into(),
        url: url.into(),
        checks,
        ..RequestDoc::default()
    }
}

/// Kết quả của từng dòng khi server trả `reply`.
async fn check(reply: Reply, checks: Vec<CheckDoc>) -> Vec<String> {
    let server = Server::start();
    server.reply("/x", reply);
    let doc = request(&server.url("/x"), checks);
    run(&collection_to_model(&Tree::leaf(Doc::Request(Box::new(
        doc,
    )))))
    .await
}

fn row(check: &str, path: &str, op: &str, value: &str) -> CheckDoc {
    CheckDoc::new(check, path, op, value)
}

fn json_row(path: &str, op: &str, value: &str) -> CheckDoc {
    row("json", path, op, value)
}

/// Mỗi dòng kèm kết quả mong đợi: trống là đạt, có chữ là hỏng với câu báo chứa chữ đó.
async fn assert_results(reply: Reply, rows: Vec<(CheckDoc, &str)>) {
    let (checks, wanted): (Vec<_>, Vec<_>) = rows.into_iter().unzip();
    let got = check(reply, checks).await;
    assert_eq!(got.len(), wanted.len(), "{got:#?}");
    for (line, wanted) in got.iter().zip(wanted) {
        if wanted.is_empty() {
            assert!(line.starts_with("+ "), "{line}");
        } else {
            assert!(
                line.starts_with("- ") && line.contains(wanted),
                "{line}\nmuốn: {wanted}"
            );
        }
    }
}

fn books() -> Reply {
    Reply::new(200)
        .header("Content-Type", "application/json; charset=utf-8")
        .header("X-Request-Id", "b7f1")
        .header("Set-Cookie", "phien=abc; Path=/")
        .body(
            r#"{"id":9007199254740993,"total":2,"rate":0.1000000000000000000001,"ok":true,
                "none":null,"tên":"Dế Mèn 📚","empty":"","a b":{"c.d":1},
                "items":[{"id":1,"tags":["x","y"]},{"id":2,"tags":[]}]}"#,
        )
}

#[tokio::test]
async fn status_time_size_headers_and_cookies() {
    assert_results(
        books(),
        vec![
            (row("status", "", "equals", "200"), ""),
            (row("status", "", "equals", "201"), "nhận được 200"),
            (row("status", "", "notEquals", "500"), ""),
            (row("status", "", "between", "200..299"), ""),
            (row("status", "", "greater", "200"), "nhận được 200"),
            (row("time", "", "less", "60000"), ""),
            (row("time", "", "greater", "60000"), "nhận được"),
            (row("size", "", "less", "100000"), ""),
            (row("size", "", "less", "1"), "nhận được"),
            (row("header", "x-request-id", "equals", "b7f1"), ""),
            (row("header", "Content-Type", "contains", "json"), ""),
            (
                row("header", "Content-Type", "startsWith", "text"),
                "application/json",
            ),
            (row("header", "X-Lạ", "exists", ""), "không có header X-Lạ"),
            (row("header", "X-Lạ", "notExists", ""), ""),
            (row("header", "X-Request-Id", "length", "4"), ""),
            (row("cookie", "phien", "equals", "abc"), ""),
            (row("cookie", "khác", "exists", ""), "không có cookie khác"),
            (row("body", "", "contains", "Dế Mèn"), ""),
            (row("body", "", "matches", "/DẾ/i"), ""),
            (row("body", "", "matches", "("), "không hợp lệ"),
            (row("body", "", "empty", ""), "nhận được"),
            (row("body", "", "endsWith", "}"), ""),
        ],
    )
    .await;
}

#[tokio::test]
async fn every_way_to_compare_a_json_value() {
    assert_results(
        books(),
        vec![
            (json_row("$.total", "equals", "2"), ""),
            (json_row("$.total", "equals", "2.0"), ""),
            (json_row("$.total", "equals", "\"2\""), "nhận được 2"),
            (json_row("$.total", "greater", "1"), ""),
            (json_row("$.total", "less", "2"), "nhận được 2"),
            (json_row("$.total", "between", "1..3"), ""),
            (json_row("$.total", "type", "integer"), ""),
            (json_row("$.total", "type", "string"), "nhận được 2"),
            (json_row("$.ok", "equals", "true"), ""),
            (json_row("$.none", "equals", "null"), ""),
            (json_row("$.none", "type", "null"), ""),
            (json_row("$.none", "exists", ""), ""),
            (json_row("$.tên", "equals", "Dế Mèn 📚"), ""),
            (json_row("$.tên", "length", "8"), ""),
            (json_row("$.empty", "equals", ""), ""),
            (json_row("$.empty", "empty", ""), ""),
            (json_row("$.empty", "notEmpty", ""), "nhận được \"\""),
            (json_row("$['a b']['c.d']", "equals", "1"), ""),
            (json_row("$.items", "type", "array"), ""),
            (json_row("$.items", "length", "2"), ""),
            (json_row("$.items", "length", "3"), "độ dài là 2"),
            (json_row("$.items", "some", r#"{"id":2}"#), ""),
            (
                json_row("$.items", "some", r#"{"id":3}"#),
                "không phần tử nào khớp",
            ),
            (json_row("$.items", "every", r#"{"id":1}"#), "phần tử thứ 2"),
            (json_row("$.items[0].tags", "contains", "y"), ""),
            (json_row("$.items[0].tags", "notContains", "y"), "nhận được"),
            (json_row("$.items[0].tags", "equals", r#"["x","y"]"#), ""),
            (json_row("$.items[*].id", "greater", "0"), ""),
            (
                json_row("$.items[*].id", "equals", "1"),
                "nhận được 2 ở kết quả thứ 2",
            ),
            (json_row("$.items[*].id", "length", "2"), ""),
            (json_row("$..id", "type", "number"), ""),
            (json_row("$.items[-1].id", "equals", "2"), ""),
            (
                json_row("$.items[5].id", "exists", ""),
                "không có $.items[5].id",
            ),
            (json_row("$.items[5].id", "notExists", ""), ""),
            (json_row("$.items[5].id", "equals", "1"), "không có"),
            (json_row("$.total", "notExists", ""), "có $.total: 2"),
            (json_row("$.toString", "exists", ""), "không có"),
            (json_row("$.", "exists", ""), "không đọc được JSONPath"),
            (json_row("$.{{a}}", "exists", ""), "không nhận {{biến}}"),
        ],
    )
    .await;
}

#[tokio::test]
async fn numbers_beyond_what_javascript_holds_are_compared_digit_by_digit() {
    assert_results(
        books(),
        vec![
            (json_row("$.id", "equals", "9007199254740993"), ""),
            (
                json_row("$.id", "equals", "9007199254740992"),
                "nhận được 9007199254740993",
            ),
            (json_row("$.id", "greater", "9007199254740992"), ""),
            (json_row("$.id", "less", "9007199254740994"), ""),
            (json_row("$.id", "type", "integer"), ""),
            (json_row("$.rate", "greater", "0.1"), ""),
            (
                json_row("$.rate", "equals", "0.1"),
                "0.1000000000000000000001",
            ),
        ],
    )
    .await;
}

#[tokio::test]
async fn a_body_that_is_not_json_or_is_empty_fails_with_a_reason() {
    assert_results(
        Reply::text("<p>không phải JSON</p>"),
        vec![(json_row("$.id", "exists", ""), "body không phải JSON")],
    )
    .await;
    assert_results(
        Reply::new(204),
        vec![
            (json_row("$.id", "exists", ""), "body trống"),
            (json_row("$.id", "notExists", ""), "body trống"),
            (row("body", "", "empty", ""), ""),
            (row("xpath", "//a", "exists", ""), "body trống"),
        ],
    )
    .await;
}

#[tokio::test]
async fn xml_and_html_are_read_with_xpath_and_css() {
    let xml = Reply::new(200)
        .header("Content-Type", "application/xml")
        .body(
            r#"<?xml version="1.0"?><soap:Envelope xmlns:soap="x"><soap:Body>
            <Books><Book id="1"><Name>Số đỏ</Name></Book><Book id="2"><Name>Tắt đèn</Name></Book></Books>
            </soap:Body></soap:Envelope>"#,
        );
    assert_results(
        xml,
        vec![
            (row("xpath", "//Book", "length", "2"), ""),
            (
                row(
                    "xpath",
                    "/soap:Envelope/Body/Books/Book[2]/Name",
                    "equals",
                    "Tắt đèn",
                ),
                "",
            ),
            (
                row("xpath", "//Book[@id='1']/Name/text()", "equals", "Số đỏ"),
                "",
            ),
            (row("xpath", "//Book[Name='Số đỏ']/@id", "equals", "1"), ""),
            (row("xpath", "//Book[last()]/@id", "equals", "2"), ""),
            (
                row("xpath", "//Book/@id", "greater", "1"),
                "nhận được \"1\"",
            ),
            (row("xpath", "//Books/*", "some", "Tắt đèn"), ""),
            (row("xpath", "//book", "exists", ""), "không có //book"),
            (row("css", "Book[id=\"2\"] Name", "equals", "Tắt đèn"), ""),
            (row("css", "Book@id", "contains", "1"), "kết quả thứ 2"),
        ],
    )
    .await;
    let html = Reply::new(200).header("Content-Type", "text/html").body(
        "<!doctype html><html><head><title>Trang chủ</title></head>\
         <body><A HREF='/a'>Một</A><br><ul><li>x<li>y</ul></body></html>",
    );
    assert_results(
        html,
        vec![
            (row("css", "title", "equals", "Trang chủ"), ""),
            (row("css", "a@href", "equals", "/a"), ""),
            (row("css", "li", "length", "2"), ""),
            (row("css", "li[", "exists", ""), "không đọc được"),
            (row("xpath", "//UL/li", "length", "2"), ""),
            (row("xpath", "//a[contains(.,'M')]", "exists", ""), ""),
            (row("xpath", "count(//a)", "exists", ""), "chưa được hỗ trợ"),
        ],
    )
    .await;
}

#[tokio::test]
async fn xpath_picks_nodes_by_part_of_their_text_or_attributes() {
    let xml = Reply::new(200)
        .header("Content-Type", "application/xml")
        .body(
            r#"<Books><Book code="vh-01"><Name>Số đỏ</Name></Book><Book code="tn-02"><Name>Tắt đèn, tập 1</Name></Book></Books>"#,
        );
    assert_results(
        xml,
        vec![
            (
                row(
                    "xpath",
                    "//Book[contains(@code,'vh')]/Name",
                    "equals",
                    "Số đỏ",
                ),
                "",
            ),
            (
                row(
                    "xpath",
                    "//Book[starts-with(Name, 'Tắt')]/@code",
                    "equals",
                    "tn-02",
                ),
                "",
            ),
            (
                row("xpath", "//Name[contains(., 'đèn, tập')]", "length", "1"),
                "",
            ),
            (row("xpath", "//Name[text()='Số đỏ']", "exists", ""), ""),
            (row("xpath", "//Name[.='Số đỏ']", "exists", ""), ""),
            (
                row("xpath", "//Name[starts-with(text(), \"Số\")]", "exists", ""),
                "",
            ),
            (
                row("xpath", "//Book[contains(@code,'zz')]", "exists", ""),
                "không có",
            ),
            (
                row("xpath", "//Book[contains(@missing,'')]", "exists", ""),
                "không có",
            ),
        ],
    )
    .await;
}

#[tokio::test]
async fn an_expected_value_that_is_not_a_number_is_said_and_never_passes() {
    let literal = vec![
        (row("status", "", "equals", "2xx"), "không phải số"),
        (row("status", "", "notEquals", "5xx"), "không phải số"),
        (row("time", "", "less", "500ms"), "không phải số"),
        (row("size", "", "between", "1..1KB"), "không phải số"),
        (row("size", "", "between", "300..200"), "lớn hơn"),
        (json_row("$.total", "greater", "nhiều"), "không phải số"),
        (json_row("$.items", "length", "hai"), "không phải số"),
    ];
    for (one, wanted) in &literal {
        let problem = describe_check(one, &[]).problem.unwrap_or_default();
        assert!(problem.contains(wanted), "{one:?}: {problem}");
    }
    // Chữ trong ô của JSONPath không phải số thì vẫn là chuỗi để so.
    assert_eq!(
        describe_check(&json_row("$.ok", "equals", "nhiều"), &[]).problem,
        None
    );
    assert_results(books(), literal).await;

    // Biến thì lúc chạy mới biết.
    let from_variable = row("status", "", "notEquals", "{{mã}}");
    assert_eq!(describe_check(&from_variable, &[]).problem, None);
    let server = Server::start();
    server.reply("/x", books());
    let collection = CollectionDoc {
        name: "C".into(),
        variables: vec![s1post_store::VariableDoc {
            name: "mã".into(),
            value: Some("5xx".into()),
            ..Default::default()
        }],
        ..CollectionDoc::default()
    };
    let mut tree = Tree::leaf(Doc::Collection(collection));
    tree.children = vec![Tree::leaf(Doc::Request(Box::new(request(
        &server.url("/x"),
        vec![from_variable],
    ))))];
    let got = run(&collection_to_model(&tree)).await;
    assert!(
        got.len() == 1 && got[0].starts_with("- ") && got[0].contains("5xx không phải số"),
        "{got:#?}"
    );
}

#[tokio::test]
async fn a_schema_is_checked_and_says_what_is_wrong() {
    let schema =
        r#"{"type":"object","required":["total"],"properties":{"total":{"type":"number"}}}"#;
    assert_results(
        books(),
        vec![
            (row("schema", "", "matches", schema), ""),
            // File viết tay không cần nói phép so khi chỉ có một.
            (row("schema", "", "", schema), ""),
            (row("schema", "$.items[0]", "matches", schema), "total"),
            (
                row("schema", "", "matches", "không phải"),
                "schema không phải một object JSON",
            ),
        ],
    )
    .await;
}

#[tokio::test]
async fn the_response_is_compared_with_a_saved_example() {
    let server = Server::start();
    server.reply(
        "/x",
        Reply::json(
            &json!({ "at": "nay", "items": [{ "id": 2, "n": "b" }, { "id": 1, "n": "a" }] }),
        ),
    );
    let example = |name: &str, status: u16, body: Value, rules: CompareRules| ExampleDoc {
        name: name.into(),
        response: ExampleResponse {
            status,
            body: body.to_string(),
            ..ExampleResponse::default()
        },
        rules,
        ..ExampleDoc::default()
    };
    let saved = json!({ "at": "xưa", "items": [{ "id": 1, "n": "a" }, { "id": 2, "n": "b" }] });
    let loose = CompareRules {
        ignored: vec!["$.at".into()],
        key: "id".into(),
        ..CompareRules::default()
    };
    let checks = ["lỏng", "chặt", "không có"]
        .map(|name| row("example", name, "matches", ""))
        .to_vec();
    let doc = RequestDoc {
        examples: vec![
            example("lỏng", 200, saved.clone(), loose),
            example("chặt", 201, saved, CompareRules::default()),
        ],
        ..request(&server.url("/x"), checks)
    };
    let got = run(&collection_to_model(&Tree::leaf(Doc::Request(Box::new(
        doc,
    )))))
    .await;
    assert_eq!(got[0], "+ Giống ví dụ đã lưu “lỏng”", "{got:#?}");
    assert!(got[1].contains("mã 200 thay vì 201"), "{}", got[1]);
    assert!(got[1].contains("$.at nhận được \"nay\""), "{}", got[1]);
    assert!(
        got[2].contains("không có ví dụ tên “không có”"),
        "{}",
        got[2]
    );
}

#[tokio::test]
async fn any_text_the_user_types_stays_text() {
    let nasty = "a\"b'c\n</script>\u{2028}\u{2029}\\ ${x} `y` */ //";
    let server = Server::start();
    server.reply("/x", Reply::json(&json!({ nasty: nasty })));
    let path = format!("$[{}]", serde_json::to_string(nasty).unwrap());
    let mut named = json_row(&path, "equals", nasty);
    named.name = nasty.into();
    let checks = vec![
        named,
        json_row(&path, "contains", "</script>\u{2028}"),
        row("header", nasty, "notExists", ""),
        row("css", nasty, "exists", ""),
    ];
    let doc = request(&server.url("/x"), checks.clone());
    let got = run(&collection_to_model(&Tree::leaf(Doc::Request(Box::new(
        doc,
    )))))
    .await;
    assert_eq!(got.len(), 4, "{got:#?}");
    assert!(
        got[..3].iter().all(|line| line.starts_with("+ ")),
        "{got:#?}"
    );
    let script = check_script(&checks, &[]);
    assert!(!script.contains('\u{2028}') && !script.contains("</script>"));
}

#[tokio::test]
async fn variables_are_filled_in_and_unfinished_or_unknown_rows_are_skipped() {
    let mut off = row("status", "", "equals", "500");
    off.enabled = false;
    let checks = vec![
        row("status", "", "equals", "{{mã}}"),
        off,
        row("header", "", "exists", ""),
        row("status", "", "equals", ""),
        row("lạ-hoắc", "x", "equals", "1"),
        row("status", "", "gần-bằng", "200"),
    ];
    let server = Server::start();
    let collection = CollectionDoc {
        name: "C".into(),
        variables: vec![s1post_store::VariableDoc {
            name: "mã".into(),
            value: Some("200".into()),
            ..Default::default()
        }],
        ..CollectionDoc::default()
    };
    let mut tree = Tree::leaf(Doc::Collection(collection));
    tree.children = vec![Tree::leaf(Doc::Request(Box::new(request(
        &server.url("/x"),
        checks,
    ))))];
    let got = run(&collection_to_model(&tree)).await;
    let marks: String = got.iter().map(|line| &line[..1]).collect();
    assert_eq!(marks, "+oooo", "{got:#?}");
}

#[tokio::test]
async fn checks_of_a_collection_and_folder_apply_to_every_request_inside() {
    let server = Server::start();
    let mut own = request(&server.url("/x"), vec![row("status", "", "less", "300")]);
    own.scripts.after_response =
        "const json = pm.response.json();\npm.test('tự viết', () => {}) // hết".into();
    let folder = FolderDoc {
        name: "F".into(),
        checks: vec![row("time", "", "less", "60000")],
        ..FolderDoc::default()
    };
    let collection = CollectionDoc {
        name: "C".into(),
        checks: vec![row("status", "", "equals", "200")],
        ..CollectionDoc::default()
    };
    let mut inner = Tree::leaf(Doc::Folder(folder));
    inner.children = vec![Tree::leaf(Doc::Request(Box::new(own)))];
    let mut tree = Tree::leaf(Doc::Collection(collection));
    tree.children = vec![inner];
    assert_eq!(
        run(&collection_to_model(&tree)).await,
        [
            "+ Mã trạng thái bằng 200",
            "+ Thời gian dưới 60000 ms",
            "+ tự viết",
            "+ Mã trạng thái nhỏ hơn 300",
        ]
    );
}

#[tokio::test]
async fn a_script_that_returns_early_does_not_skip_the_table() {
    let server = Server::start();
    server.reply("/x", Reply::new(500));
    let rows = || vec![row("status", "", "equals", "200")];
    for script in [
        "if (pm.response.code !== 200) return;\npm.test('tự viết', () => {});",
        "const a = [1].map((x) => { return x; });\nreturn // hết",
        "await 1; return;\n",
    ] {
        let mut doc = request(&server.url("/x"), rows());
        doc.scripts.after_response = script.into();
        let tree = Tree::leaf(Doc::Request(Box::new(doc)));
        let model = collection_to_model(&tree);
        assert_eq!(
            run(&model).await,
            ["- Mã trạng thái bằng 200 | nhận được 500"],
            "{script}"
        );
        // Lớp bọc không lọt vào script của người dùng khi nhập lại.
        let back = collection_from_model(&Collection::from_value(&model.to_value()).unwrap());
        assert_eq!(
            parts(&back),
            [(vec![], String::new()), (rows(), script.into())]
        );
    }
    let mut doc = request(&server.url("/x"), rows());
    doc.scripts.after_response = "if (1) return;\n\nthrow new Error('x')".into();
    let shown = collection_to_model(&Tree::leaf(Doc::Request(Box::new(doc)))).to_value();
    assert!(
        shown.to_string().contains("try { if (1) return;"),
        "{shown}"
    );
}

#[test]
fn titles_are_sentences() {
    let title = |check: &str, path: &str, op: &str, value: &str| {
        describe_check(&row(check, path, op, value), &[]).title
    };
    assert_eq!(
        title("status", "", "equals", "200"),
        "Mã trạng thái bằng 200"
    );
    assert_eq!(title("time", "", "less", "500"), "Thời gian dưới 500 ms");
    assert_eq!(
        title("json", "$.user.id", "type", "number"),
        "$.user.id là số"
    );
    assert_eq!(title("json", "$.id", "exists", ""), "Có $.id");
    assert_eq!(title("header", "ETag", "exists", ""), "Có header ETag");
    assert_eq!(
        title("status", "", "between", "200..299"),
        "Mã trạng thái trong khoảng 200 đến 299"
    );
    let long = title("body", "", "contains", &"dài ".repeat(100));
    assert!(long.ends_with('…') && long.chars().count() < 90, "{long}");
}

#[test]
fn rows_from_a_newer_version_and_hand_written_yaml_are_kept() {
    let yaml = json!({
        "name": "R",
        "checks": [
            { "check": "status", "is": "equals", "value": 200 },
            { "check": "grpc-trailer", "path": "x", "is": "equals", "value": [1, 2], "retry": 3 },
        ]
    });
    let doc: RequestDoc = serde_json::from_value(yaml.clone()).unwrap();
    assert_eq!(doc.checks[0].expected(), "200");
    let written = serde_json::to_value(&doc).unwrap();
    assert_eq!(written["checks"][1]["value"], json!([1, 2]));
    assert_eq!(written["checks"][1]["retry"], 3);
}

fn tree_with_checks() -> Tree {
    let mut off = json_row("$.id", "equals", "9007199254740993");
    off.enabled = false;
    off.extra.insert("moi".into(), json!(true));
    let example = ExampleDoc {
        id: "v1".into(),
        name: "OK".into(),
        response: ExampleResponse {
            status: 200,
            body: "{\"a\":1}".into(),
            ..ExampleResponse::default()
        },
        ..ExampleDoc::default()
    };
    let mut doc = request(
        "http://a.test",
        vec![
            off,
            row("example", "OK", "matches", ""),
            json_row("$.a", "equals", "</x>\u{2028}"),
        ],
    );
    doc.examples = vec![example];
    doc.scripts.after_response = "const a = 1;\n".into();
    let folder = FolderDoc {
        name: "F".into(),
        checks: vec![row("time", "", "less", "500")],
        ..FolderDoc::default()
    };
    let collection = CollectionDoc {
        name: "C".into(),
        checks: vec![row("status", "", "equals", "200")],
        ..CollectionDoc::default()
    };
    let mut inner = Tree::leaf(Doc::Folder(folder));
    inner.children = vec![Tree::leaf(Doc::Request(Box::new(doc)))];
    let mut tree = Tree::leaf(Doc::Collection(collection));
    tree.children = vec![inner];
    tree
}

/// Bảng của collection, folder và request, cùng script đi kèm.
fn parts(tree: &Tree) -> Vec<(Vec<CheckDoc>, String)> {
    let mut found = vec![];
    tree.visit(&mut |node| match node.doc.as_ref() {
        Doc::Collection(doc) => {
            found.push((doc.checks.clone(), doc.scripts.after_response.clone()))
        }
        Doc::Folder(doc) => found.push((doc.checks.clone(), doc.scripts.after_response.clone())),
        Doc::Request(doc) => found.push((doc.checks.clone(), doc.scripts.after_response.clone())),
        Doc::Environment(_) | Doc::Dataset(_) | Doc::WebSocket(_) | Doc::Grpc(_) | Doc::Mock(_) => {
        }
    });
    found
}

#[test]
fn a_round_trip_through_postman_gives_the_table_back_without_doubling_it() {
    let tree = tree_with_checks();
    let mut current = tree.clone();
    for _ in 0..3 {
        let exported = collection_to_model(&current).to_value();
        let text = exported.to_string();
        assert_eq!(text.matches("s1post:checks:begin").count(), 3);
        current = collection_from_model(&Collection::from_value(&exported).unwrap());
        assert_eq!(parts(&current), parts(&tree));
    }
}

#[test]
fn a_block_edited_by_hand_stays_a_script() {
    let tree = tree_with_checks();
    let collection = collection_to_model(&tree).to_value();
    for (from, to) in [
        ("less(responseTime", "greater(responseTime"),
        ("s1post:checks:end", "s1post:checks:end\",\"more();"),
    ] {
        let edited = collection.to_string().replacen(from, to, 1);
        let edited: Value = serde_json::from_str(&edited).unwrap();
        let back = collection_from_model(&Collection::from_value(&edited).unwrap());
        let kept: Vec<_> = parts(&back)
            .into_iter()
            .filter(|(checks, _)| checks.is_empty())
            .collect();
        assert_eq!(kept.len(), 1, "{from}");
        assert!(kept[0].1.contains("s1post:checks:begin"), "{from}");
        // Xuất lại không chèn thêm đoạn nào.
        let again = collection_to_model(&back).to_value().to_string();
        assert_eq!(again.matches("s1post:checks:begin").count(), 3);
    }
}

#[test]
fn only_a_whole_untouched_block_at_the_end_is_taken_back() {
    assert_eq!(split_checks("pm.test('a', () => {});", &[]), None);
    assert_eq!(split_checks("// s1post:checks:begin", &[]), None);
}
