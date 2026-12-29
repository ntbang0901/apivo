//! The check table run by the real engine, and round trips through the Postman format.

use std::sync::{Arc, Mutex};

use apivo_model::{Collection, Event as Script, Listen};
use apivo_runner::{Event, FileAccess, Listener, RunOptions, Runner, RunnerConfig};
use apivo_script::TestStatus;
use apivo_store::{
    CheckDoc, CollectionDoc, CompareRules, Doc, ExampleDoc, ExampleResponse, FolderDoc, RequestDoc,
    Tree, check_reported, check_script, collection_from_model, collection_to_model, describe_check,
    split_checks,
};
use apivo_testkit::{Reply, Server};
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
            seen.push(format!("script error: {}", failure.error));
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
        name: "View".into(),
        url: url.into(),
        checks,
        ..RequestDoc::default()
    }
}

/// The result of each row when the server answers `reply`.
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

/// Each row with its expected result: empty passes, text means it fails with a message containing it.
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
                "{line}\nexpected: {wanted}"
            );
        }
    }
}

fn books() -> Reply {
    Reply::new(200)
        .header("Content-Type", "application/json; charset=utf-8")
        .header("X-Request-Id", "b7f1")
        .header("Set-Cookie", "session=abc; Path=/")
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
            (row("status", "", "equals", "201"), "got 200"),
            (row("status", "", "notEquals", "500"), ""),
            (row("status", "", "between", "200..299"), ""),
            (row("status", "", "greater", "200"), "got 200"),
            (row("time", "", "less", "60000"), ""),
            (row("time", "", "greater", "60000"), "got "),
            (row("size", "", "less", "100000"), ""),
            (row("size", "", "less", "1"), "got "),
            (row("header", "x-request-id", "equals", "b7f1"), ""),
            (row("header", "Content-Type", "contains", "json"), ""),
            (
                row("header", "Content-Type", "startsWith", "text"),
                "application/json",
            ),
            (
                row("header", "X-Missing", "exists", ""),
                "no header X-Missing",
            ),
            (row("header", "X-Missing", "notExists", ""), ""),
            (row("header", "X-Request-Id", "length", "4"), ""),
            (row("cookie", "session", "equals", "abc"), ""),
            (row("cookie", "other", "exists", ""), "no cookie other"),
            (row("body", "", "contains", "Dế Mèn"), ""),
            (row("body", "", "matches", "/DẾ/i"), ""),
            (
                row("body", "", "matches", "("),
                "invalid regular expression",
            ),
            (row("body", "", "empty", ""), "got "),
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
            (json_row("$.total", "equals", "\"2\""), "got 2"),
            (json_row("$.total", "greater", "1"), ""),
            (json_row("$.total", "less", "2"), "got 2"),
            (json_row("$.total", "between", "1..3"), ""),
            (json_row("$.total", "type", "integer"), ""),
            (json_row("$.total", "type", "string"), "got 2"),
            (json_row("$.ok", "equals", "true"), ""),
            (json_row("$.none", "equals", "null"), ""),
            (json_row("$.none", "type", "null"), ""),
            (json_row("$.none", "exists", ""), ""),
            (json_row("$.tên", "equals", "Dế Mèn 📚"), ""),
            (json_row("$.tên", "length", "8"), ""),
            (json_row("$.empty", "equals", ""), ""),
            (json_row("$.empty", "empty", ""), ""),
            (json_row("$.empty", "notEmpty", ""), "got \"\""),
            (json_row("$['a b']['c.d']", "equals", "1"), ""),
            (json_row("$.items", "type", "array"), ""),
            (json_row("$.items", "length", "2"), ""),
            (json_row("$.items", "length", "3"), "length is 2"),
            (json_row("$.items", "some", r#"{"id":2}"#), ""),
            (
                json_row("$.items", "some", r#"{"id":3}"#),
                "no item matches",
            ),
            (json_row("$.items", "every", r#"{"id":1}"#), "item 2"),
            (json_row("$.items[0].tags", "contains", "y"), ""),
            (json_row("$.items[0].tags", "notContains", "y"), "got "),
            (json_row("$.items[0].tags", "equals", r#"["x","y"]"#), ""),
            (json_row("$.items[*].id", "greater", "0"), ""),
            (
                json_row("$.items[*].id", "equals", "1"),
                "got 2 at result 2",
            ),
            (json_row("$.items[*].id", "length", "2"), ""),
            (json_row("$..id", "type", "number"), ""),
            (json_row("$.items[-1].id", "equals", "2"), ""),
            (json_row("$.items[5].id", "exists", ""), "no $.items[5].id"),
            (json_row("$.items[5].id", "notExists", ""), ""),
            (json_row("$.items[5].id", "equals", "1"), "no $.items[5].id"),
            (json_row("$.total", "notExists", ""), "found $.total: 2"),
            (json_row("$.toString", "exists", ""), "no $.toString"),
            (json_row("$.", "exists", ""), "cannot read JSONPath"),
            (
                json_row("$.{{a}}", "exists", ""),
                "does not accept {{variables}}",
            ),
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
                "got 9007199254740993",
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
        Reply::text("<p>not JSON</p>"),
        vec![(json_row("$.id", "exists", ""), "body is not JSON")],
    )
    .await;
    assert_results(
        Reply::new(204),
        vec![
            (json_row("$.id", "exists", ""), "body is empty"),
            (json_row("$.id", "notExists", ""), "body is empty"),
            (row("body", "", "empty", ""), ""),
            (row("xpath", "//a", "exists", ""), "body is empty"),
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
            (row("xpath", "//Book/@id", "greater", "1"), "got \"1\""),
            (row("xpath", "//Books/*", "some", "Tắt đèn"), ""),
            (row("xpath", "//book", "exists", ""), "no //book"),
            (row("css", "Book[id=\"2\"] Name", "equals", "Tắt đèn"), ""),
            (row("css", "Book@id", "contains", "1"), "at result 2"),
        ],
    )
    .await;
    let html = Reply::new(200).header("Content-Type", "text/html").body(
        "<!doctype html><html><head><title>Home</title></head>\
         <body><A HREF='/a'>One</A><br><ul><li>x<li>y</ul></body></html>",
    );
    assert_results(
        html,
        vec![
            (row("css", "title", "equals", "Home"), ""),
            (row("css", "a@href", "equals", "/a"), ""),
            (row("css", "li", "length", "2"), ""),
            (row("css", "li[", "exists", ""), "cannot read CSS selector"),
            (row("xpath", "//UL/li", "length", "2"), ""),
            (row("xpath", "//a[contains(.,'O')]", "exists", ""), ""),
            (
                row("xpath", "count(//a)", "exists", ""),
                "not supported yet",
            ),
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
                "no //Book",
            ),
            (
                row("xpath", "//Book[contains(@missing,'')]", "exists", ""),
                "no //Book",
            ),
        ],
    )
    .await;
}

#[tokio::test]
async fn an_expected_value_that_is_not_a_number_is_said_and_never_passes() {
    let literal = vec![
        (row("status", "", "equals", "2xx"), "is not a number"),
        (row("status", "", "notEquals", "5xx"), "is not a number"),
        (row("time", "", "less", "500ms"), "is not a number"),
        (row("size", "", "between", "1..1KB"), "is not a number"),
        (row("size", "", "between", "300..200"), "is greater than"),
        (json_row("$.total", "greater", "many"), "is not a number"),
        (json_row("$.items", "length", "two"), "is not a number"),
    ];
    for (one, wanted) in &literal {
        let problem = describe_check(one, &[]).problem.unwrap_or_default();
        assert!(problem.contains(wanted), "{one:?}: {problem}");
    }
    // Text in a JSONPath row that is not a number is still a string to compare with.
    assert_eq!(
        describe_check(&json_row("$.ok", "equals", "many"), &[]).problem,
        None
    );
    assert_results(books(), literal).await;

    // A variable is only known at run time.
    let from_variable = row("status", "", "notEquals", "{{mã}}");
    assert_eq!(describe_check(&from_variable, &[]).problem, None);
    let server = Server::start();
    server.reply("/x", books());
    let collection = CollectionDoc {
        name: "C".into(),
        variables: vec![apivo_store::VariableDoc {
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
        got.len() == 1 && got[0].starts_with("- ") && got[0].contains("5xx is not a number"),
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
            // A hand-written file need not name the comparison when there is only one.
            (row("schema", "", "", schema), ""),
            (row("schema", "$.items[0]", "matches", schema), "total"),
            (
                row("schema", "", "matches", "nope"),
                "the schema is not a JSON object",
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
            &json!({ "at": "now", "items": [{ "id": 2, "n": "b" }, { "id": 1, "n": "a" }] }),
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
    let saved = json!({ "at": "then", "items": [{ "id": 1, "n": "a" }, { "id": 2, "n": "b" }] });
    let loose = CompareRules {
        ignored: vec!["$.at".into()],
        key: "id".into(),
        ..CompareRules::default()
    };
    let checks = ["loose", "strict", "absent"]
        .map(|name| row("example", name, "matches", ""))
        .to_vec();
    let doc = RequestDoc {
        examples: vec![
            example("loose", 200, saved.clone(), loose),
            example("strict", 201, saved, CompareRules::default()),
        ],
        ..request(&server.url("/x"), checks)
    };
    let got = run(&collection_to_model(&Tree::leaf(Doc::Request(Box::new(
        doc,
    )))))
    .await;
    assert_eq!(got[0], "+ Same as saved example “loose”", "{got:#?}");
    assert!(got[1].contains("status 200 instead of 201"), "{}", got[1]);
    assert!(got[1].contains("$.at got \"now\""), "{}", got[1]);
    assert!(got[2].contains("no example named “absent”"), "{}", got[2]);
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
        row("made-up", "x", "equals", "1"),
        row("status", "", "about", "200"),
    ];
    let server = Server::start();
    let collection = CollectionDoc {
        name: "C".into(),
        variables: vec![apivo_store::VariableDoc {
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
        "const json = pm.response.json();\npm.test('by hand', () => {}) // end".into();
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
            "+ Status code equals 200",
            "+ Time is under 60000 ms",
            "+ by hand",
            "+ Status code is less than 300",
        ]
    );
}

#[tokio::test]
async fn a_script_that_returns_early_does_not_skip_the_table() {
    let server = Server::start();
    server.reply("/x", Reply::new(500));
    let rows = || vec![row("status", "", "equals", "200")];
    for script in [
        "if (pm.response.code !== 200) return;\npm.test('by hand', () => {});",
        "const a = [1].map((x) => { return x; });\nreturn // end",
        "await 1; return;\n",
    ] {
        let mut doc = request(&server.url("/x"), rows());
        doc.scripts.after_response = script.into();
        let tree = Tree::leaf(Doc::Request(Box::new(doc)));
        let model = collection_to_model(&tree);
        assert_eq!(
            run(&model).await,
            ["- Status code equals 200 | got 500"],
            "{script}"
        );
        // The wrapper does not leak into the user's script on re-import.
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
        "Status code equals 200"
    );
    assert_eq!(title("time", "", "less", "500"), "Time is under 500 ms");
    assert_eq!(
        title("json", "$.user.id", "type", "number"),
        "$.user.id has type number"
    );
    assert_eq!(title("json", "$.id", "exists", ""), "$.id exists");
    assert_eq!(title("header", "ETag", "exists", ""), "Header ETag exists");
    assert_eq!(
        title("status", "", "between", "200..299"),
        "Status code is between 200 and 299"
    );
    let long = title("body", "", "contains", &"long ".repeat(100));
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
    off.extra.insert("new".into(), json!(true));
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

/// The tables of the collection, folder and request, with their scripts.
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
        assert_eq!(text.matches("apivo:checks:begin").count(), 3);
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
        ("apivo:checks:end", "apivo:checks:end\",\"more();"),
    ] {
        let edited = collection.to_string().replacen(from, to, 1);
        let edited: Value = serde_json::from_str(&edited).unwrap();
        let back = collection_from_model(&Collection::from_value(&edited).unwrap());
        let kept: Vec<_> = parts(&back)
            .into_iter()
            .filter(|(checks, _)| checks.is_empty())
            .collect();
        assert_eq!(kept.len(), 1, "{from}");
        assert!(kept[0].1.contains("apivo:checks:begin"), "{from}");
        // Exporting again inserts no further block.
        let again = collection_to_model(&back).to_value().to_string();
        assert_eq!(again.matches("apivo:checks:begin").count(), 3);
    }
}

#[test]
fn only_a_whole_untouched_block_at_the_end_is_taken_back() {
    assert_eq!(split_checks("pm.test('a', () => {});", &[]), None);
    assert_eq!(split_checks("// apivo:checks:begin", &[]), None);
}

/// A block as users' files hold it, written when the text was still Vietnamese.
const BEFORE: &str = include_str!("fixtures/checks_before_english.js");

#[tokio::test]
async fn a_block_written_before_messages_were_english_is_still_a_table() {
    let old = BEFORE.trim_end();
    let rows = vec![row("status", "", "equals", "200")];
    assert_eq!(split_checks(old, &[]), Some((String::new(), rows.clone())));
    let typed = format!("let a = 1;\n{old}");
    assert_eq!(
        split_checks(&typed, &[]),
        Some(("let a = 1;".to_owned(), rows.clone()))
    );

    // Until it is saved again it runs as written, so its results carry the old names.
    let script = Script {
        listen: Listen::Test,
        source: old.to_owned(),
        disabled: false,
        extra: Default::default(),
    };
    let reported = check_reported(&[script], &[]);
    let names: Vec<&str> = reported.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["Mã trạng thái bằng 200"]);
    assert_eq!(reported[0].1, describe_check(&rows[0], &[]).key);

    let server = Server::start();
    server.reply("/x", Reply::new(500));
    let mut doc = request(&server.url("/x"), vec![]);
    doc.scripts.after_response = old.into();
    let model = collection_to_model(&Tree::leaf(Doc::Request(Box::new(doc))));
    assert_eq!(
        run(&model).await,
        ["- Mã trạng thái bằng 200 | nhận được 500"]
    );
}

/// The app had another name when this was exported: its marks differ, the table is the same.
#[test]
fn a_block_exported_under_the_earlier_name_is_still_a_table_and_is_not_doubled() {
    let tree = tree_with_checks();
    let exported = collection_to_model(&tree).to_value().to_string();
    let earlier = exported
        .replace("apivo:checks", "s1post:checks")
        .replace("table in apivo.", "table in s1post.")
        .replace("\"x-apivo\"", "\"x-s1post\"");
    assert_eq!(earlier.matches("s1post:checks:begin").count(), 3);
    let earlier: Value = serde_json::from_str(&earlier).unwrap();
    let back = collection_from_model(&Collection::from_value(&earlier).unwrap());
    assert_eq!(parts(&back), parts(&tree));
    let again = collection_to_model(&back).to_value().to_string();
    assert_eq!(again.matches("apivo:checks:begin").count(), 3);
    assert!(!again.contains("s1post"), "{again}");
}
