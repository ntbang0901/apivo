mod json;

use s1post_store::{CollectionDoc, Doc, Field, SavedMessage, SocketMessage, Tree, WebSocketDoc};
use s1post_testkit::{Reply, Server};
use serde_json::json;

use super::hide_secrets;
use crate::testing::*;
use crate::{Alone, Bundle};

/// Runs all the way: the server receives exactly what the original file writes.
#[tokio::test(flavor = "multi_thread")]
async fn secrets_inside_xml_graphql_and_scripts_leave_the_workspace_and_are_still_sent() {
    let server = Server::start();
    for path in ["/soap", "/gql", "/raw", "/js"] {
        server.reply(path, Reply::json(&json!({ "ok": true })));
    }
    let base = server.url("");
    let file = format!(
        r#"### XML
POST {base}/soap
Content-Type: text/xml

<Envelope><wsse:Password Type="x">mat-khau-xml-7731</wsse:Password><login token="tok-thuoc-tinh-88"/><key>abc</key></Envelope>

### GraphQL
GRAPHQL {base}/gql

mutation {{ login(password: "mk-graphql-5521", user: "lan") {{ id }} }}

### JSON
POST {base}/raw
Content-Type: application/json

{{"query": "mutation {{ login(password: \"mk-trong-json-91\") {{ id }} }}"}}

### Script
< {{%
  client.global.set("apiToken", "tok-trong-script-4410");
  const password = 'mk-trong-script-2';
  const header = "Bearer abcdef-123456-script";
  request.variables.set("used", password + "|" + header + "|" + `khoa: tok-trong-script-4410`);
%}}
GET {base}/js
X-Used: {{{{used}}}}
X-Token: {{{{apiToken}}}}
"#
    );
    let bundle = read("bi-mat.http", file.as_bytes()).unwrap();
    let written = written(&bundle);
    for secret in [
        "mat-khau-xml-7731",
        "tok-thuoc-tinh-88",
        "mk-graphql-5521",
        "mk-trong-json-91",
        "tok-trong-script-4410",
        "mk-trong-script-2",
        "abcdef-123456-script",
    ] {
        assert!(!written.contains(secret), "{secret}: {written}");
    }
    assert!(written.contains("<key>abc</key>"), "{written}");
    let results = run(&bundle, &server).await;
    assert!(results.is_empty(), "{results:#?}");
    let sent = server.requests();
    let body = |index: usize| String::from_utf8_lossy(&sent[index].body).into_owned();
    for (index, words) in [
        (0, ">mat-khau-xml-7731</wsse:Password>"),
        (0, "token=\"tok-thuoc-tinh-88\""),
        (1, "mk-graphql-5521"),
        (2, "mk-trong-json-91"),
    ] {
        assert!(body(index).contains(words), "{words}: {}", body(index));
    }
    assert_eq!(
        sent[3].header("X-Used"),
        Some("mk-trong-script-2|Bearer abcdef-123456-script|khoa: tok-trong-script-4410")
    );
    assert_eq!(sent[3].header("X-Token"), Some("tok-trong-script-4410"));
}

#[test]
fn a_common_word_used_as_a_password_does_not_rewrite_the_code() {
    let source = "meta {\n  name: A\n}\n\nget {\n  url: https://a.test/reset-password\n  auth: basic\n}\n\n\
        auth:basic {\n  username: an\n  password: password\n}\n\n\
        script:pre-request {\n  const password = \"della\";\n  const tokenKey = \"access_token\";\n}\n";
    let bundle = read("a.bru", source.as_bytes()).unwrap();
    let request = request(&bundle, "A");
    assert_eq!(request.url, "https://a.test/reset-password");
    let script = &request.scripts.before_request;
    assert!(script.starts_with("const password = "), "{script}");
    assert!(
        script.contains("const tokenKey = \"access_token\";"),
        "{script}"
    );
    assert!(!script.contains("della"), "{script}");
}

/// A value with text such as `secret` or `pass` is still a real password under the name of a password.
#[test]
fn a_password_made_of_secret_sounding_words_is_still_hidden() {
    let file = r#"### XML
POST https://api.test/soap
Content-Type: text/xml

<a><password>rat-secret-pass</password><apiKey>khoa-token-cua-toi</apiKey></a>

### Script
< {%
  const password = "my-secret-pass";
  const tokenKey = "access_token";
%}
GET https://api.test/js
"#;
    let bundle = read("tu-khoa.http", file.as_bytes()).unwrap();
    let written = written(&bundle);
    for secret in ["rat-secret-pass", "my-secret-pass", "khoa-token-cua-toi"] {
        assert!(!written.contains(secret), "{secret}: {written}");
    }
    assert!(written.contains("access_token"), "{written}");
}

/// Replacing the short token first would leave the tail of the long one in the file.
#[test]
fn a_secret_that_starts_another_secret_does_not_leave_its_tail_behind() {
    let file = "GET https://api.test/a\nAuthorization: Bearer khoa-chung-01\n\n###\n\
                POST https://api.test/b\nX-Api-Key: khoa-chung-01-phan-duoi-rieng\n\n\
                ghi: khoa-chung-01-phan-duoi-rieng và khoa-chung-01\n";
    let bundle = read("a.http", file.as_bytes()).unwrap();
    let written = written(&bundle);
    assert!(!written.contains("phan-duoi-rieng"), "{written}");
    assert!(
        written.contains("ghi: {{apiKey}} và {{token}}"),
        "{written}"
    );
}

/// A browser capture may hold a thousand cookies, and listing every name would bury the preview.
#[test]
fn the_note_names_only_a_few_of_many_hidden_secrets() {
    let file: String = (1..=30)
        .map(|at| {
            format!("### {at}\nGET https://a.test/{at}\nCookie: sid=phien-lam-viec-{at}-xyz\n\n")
        })
        .collect();
    let bundle = read("nhieu.http", file.as_bytes()).unwrap();
    let note = bundle
        .notes
        .iter()
        .find(|note| note.text.contains("collection (30)"));
    let text = &note.expect("there is a note").text;
    assert!(text.contains("cookie8 and 22 more."), "{text}");
    assert!(!text.contains("cookie9"), "{text}");
}

/// The opening message of a WebSocket is often the sign-in.
#[test]
fn secrets_of_a_websocket_leave_the_workspace_too() {
    let socket = WebSocketDoc {
        name: "Giá".into(),
        description: "Dùng khóa tok-ws-header-1 để thử".into(),
        url: "wss://an:mk-ws-dia-chi@gia.test/ws".into(),
        params: vec![Field::new("api_key", "tok-ws-tham-so")],
        headers: vec![Field::new("Authorization", "Bearer tok-ws-header-1")],
        message: SocketMessage {
            text: r#"{"op":"login","password":"mk-ws-dang-soan"}"#.into(),
            ..SocketMessage::default()
        },
        messages: vec![SavedMessage {
            text: r#"{"op":"auth","token":"tok-ws-da-luu","again":"tok-ws-header-1"}"#.into(),
            ..SavedMessage::default()
        }],
        ..WebSocketDoc::default()
    };
    let mut tree = Tree::leaf(Doc::Collection(CollectionDoc::default()));
    tree.children
        .push(Tree::leaf(Doc::WebSocket(Box::new(socket))));
    hide_secrets(&mut tree, &Alone, &mut Bundle::default());

    let Doc::WebSocket(socket) = tree.children[0].doc.as_ref() else {
        panic!("lost the WebSocket");
    };
    let written = serde_json::to_string(socket).unwrap();
    for secret in [
        "mk-ws-dia-chi",
        "tok-ws-tham-so",
        "tok-ws-header-1",
        "mk-ws-dang-soan",
        "tok-ws-da-luu",
    ] {
        assert!(!written.contains(secret), "{secret}: {written}");
    }
    assert_eq!(
        socket.headers[0].value.as_deref(),
        Some("Bearer {{token}}"),
        "{written}"
    );
    let Doc::Collection(collection) = tree.doc.as_ref() else {
        panic!("lost the collection");
    };
    assert_eq!(collection.variables.len(), 5, "{:?}", collection.variables);
    assert!(collection.variables.iter().all(|variable| variable.secret));
}
