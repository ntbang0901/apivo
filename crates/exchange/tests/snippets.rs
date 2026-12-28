//! The code generated for every language, compared with the sample files in `tests/snippets`.
//!
//! After changing the output on purpose, run again with `S1POST_WRITE_SNIPPETS=1` and read the differences in Git.

use std::{fs, path::PathBuf};

use s1post_exchange::read_curl;
use s1post_exchange::snippet::{
    Gap, Login, PartContent, SnippetBody, SnippetPart, SnippetRequest, target, targets,
};
use serde_json::{Map, Value, json};

const BODY: &str = "{\n  \"tên\": \"Bún 'chả' `Hà Nội` 🙂\",\n  \"giá\": 9007199254740993,\n  \"mẫu\": \"${a} #{b} %s \\\\ \\n\"\n}";

fn base() -> SnippetRequest {
    SnippetRequest {
        method: "GET".into(),
        url: "https://api.example.com/tìm?q=a%20b&x[]=1&t=%F0%9F%99%82".replace("tìm", "t%C3%ACm"),
        follow_redirects: true,
        verify_tls: true,
        ..SnippetRequest::default()
    }
}

fn pairs(rows: &[(&str, &str)]) -> Vec<(String, String)> {
    let own = |(name, value): &(&str, &str)| (name.to_string(), value.to_string());
    rows.iter().map(own).collect()
}

fn part(name: &str, value: &str, kind: Option<&str>) -> SnippetPart {
    SnippetPart {
        name: name.into(),
        content: PartContent::Text(value.into()),
        content_type: kind.map(Into::into),
    }
}

fn login(kind: &str, params: &[(&str, &str)]) -> Option<Login> {
    Some(Login {
        kind: kind.into(),
        params: pairs(params),
    })
}

fn cases() -> Vec<(&'static str, SnippetRequest)> {
    vec![
        ("get", base()),
        (
            "headers",
            SnippetRequest {
                headers: pairs(&[
                    ("X-Tag", "một"),
                    ("X-Tag", "it's \"two\""),
                    ("X-Empty", ""),
                    ("Cookie", "a=1"),
                    ("Authorization", "Bearer {{token}}"),
                ]),
                url: "{{base}}/users/{{id}}".into(),
                ..base()
            },
        ),
        (
            "json",
            SnippetRequest {
                method: "POST".into(),
                headers: pairs(&[("Content-Type", "application/json")]),
                body: SnippetBody::Text(BODY.into()),
                ..base()
            },
        ),
        (
            "form",
            SnippetRequest {
                method: "POST".into(),
                headers: pairs(&[("Content-Type", "application/x-www-form-urlencoded")]),
                body: SnippetBody::Form(pairs(&[
                    ("món", "phở & bún"),
                    ("món", "@chè=1"),
                    ("khóa", "{{token}}"),
                    ("", ""),
                ])),
                ..base()
            },
        ),
        (
            "multipart",
            SnippetRequest {
                method: "POST".into(),
                body: SnippetBody::Multipart(vec![
                    part("tên", "Nguyễn; \"An\"", None),
                    part("json", "{\"a\": 1}", Some("application/json")),
                    SnippetPart {
                        name: "ảnh".into(),
                        content: PartContent::File {
                            path: "ảnh/con mèo.png".into(),
                            name: "con mèo.png".into(),
                            guessed: true,
                        },
                        content_type: Some("image/png".into()),
                    },
                ]),
                ..base()
            },
        ),
        (
            "quotes in a file name",
            SnippetRequest {
                method: "POST".into(),
                body: SnippetBody::Multipart(vec![SnippetPart {
                    name: "file".into(),
                    content: PartContent::File {
                        path: "a.png".into(),
                        name: "\"a\".png".into(),
                        guessed: false,
                    },
                    content_type: Some("image/png".into()),
                }]),
                ..base()
            },
        ),
        (
            "file",
            SnippetRequest {
                method: "PUT".into(),
                headers: pairs(&[("Content-Type", "application/octet-stream")]),
                body: SnippetBody::File("dữ liệu/a.bin".into()),
                ..base()
            },
        ),
        (
            "login and limits",
            SnippetRequest {
                method: "DELETE".into(),
                login: login("basic", &[("username", "an"), ("password", "mật'khẩu")]),
                follow_redirects: false,
                timeout_ms: 1500,
                verify_tls: false,
                http2: true,
                ..base()
            },
        ),
        (
            "header letters",
            SnippetRequest {
                headers: pairs(&[("X-Tên", "Phở {{món}}"), ("X-Hai", "{{món}}")]),
                ..base()
            },
        ),
        (
            "own method",
            SnippetRequest {
                method: "PURGE".into(),
                body: SnippetBody::Text("xin chào".into()),
                ..base()
            },
        ),
    ]
}

/// Auth types that some libraries can do themselves.
fn logins(kinds: &[&str]) -> Vec<(String, SnippetRequest)> {
    kinds
        .iter()
        .filter(|kind| **kind != "basic")
        .map(|kind| {
            let params: &[(&str, &str)] = match *kind {
                "awsv4" => &[
                    ("accessKey", "{{access}}"),
                    ("secretKey", "{{secret}}"),
                    ("sessionToken", "{{session}}"),
                    ("region", "ap-southeast-1"),
                    ("service", "s3"),
                ],
                "hawk" => &[("authId", "an"), ("authKey", "{{key}}")],
                "oauth1" => &[("consumerKey", "an"), ("consumerSecret", "{{secret}}")],
                "jwt" => &[("algorithm", "HS256"), ("secret", "{{secret}}")],
                "asap" => &[("kid", "an"), ("privateKey", "{{key}}")],
                "edgegrid" => &[("clientToken", "{{token}}"), ("baseURL", "")],
                _ => &[
                    ("username", "an"),
                    ("password", "{{password}}"),
                    ("domain", ""),
                    // Only the app reads this key.
                    ("disableRetryRequest", "true"),
                ],
            };
            let request = SnippetRequest {
                login: login(kind, params),
                ..base()
            };
            (format!("login {kind}"), request)
        })
        .collect()
}

#[test]
fn every_language_writes_the_code_in_its_sample() {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/snippets");
    let rewriting = std::env::var_os("S1POST_WRITE_SNIPPETS").is_some();
    let mut wrong = vec![];
    for target in targets() {
        let mut shown = String::new();
        let cases = cases()
            .into_iter()
            .map(|(name, one)| (name.to_owned(), one));
        for (name, request) in cases.chain(logins(target.logins)) {
            let snippet = target.write(&request, &Map::new());
            shown += &format!("=== {name}\n{}\n", snippet.code);
            for gap in snippet.gaps {
                shown += &format!("--- {gap:?}\n");
            }
        }
        let path = folder.join(format!("{}.txt", target.id));
        if rewriting {
            fs::create_dir_all(&folder).unwrap();
            fs::write(&path, &shown).unwrap();
        } else if fs::read_to_string(&path).unwrap_or_default() != shown {
            wrong.push(target.id);
        }
    }
    assert!(
        wrong.is_empty(),
        "differs from the sample: {}",
        wrong.join(", ")
    );
}

#[test]
fn every_target_has_its_own_name_and_a_known_highlighter() {
    let mut ids: Vec<_> = targets().iter().map(|target| target.id).collect();
    let mut names: Vec<_> = targets()
        .iter()
        .map(|target| (target.language, target.library))
        .collect();
    let count = ids.len();
    ids.sort_unstable();
    ids.dedup();
    names.sort_unstable();
    names.dedup();
    assert_eq!((ids.len(), names.len()), (count, count));
    assert!(targets().iter().all(|one| !one.highlight.is_empty()));
}

fn curl(request: &SnippetRequest, values: Value) -> String {
    let Value::Object(values) = values else {
        panic!("expected an object")
    };
    target("curl").unwrap().write(request, &values).code
}

fn posted(body: &str) -> SnippetRequest {
    SnippetRequest {
        method: "POST".into(),
        url: "http://a.vn/".into(),
        headers: pairs(&[("A", "b")]),
        body: SnippetBody::Text(body.into()),
        ..base()
    }
}

#[test]
fn the_user_decides_how_a_command_looks() {
    let request = posted("x!");
    assert_eq!(
        curl(&request, json!({ "multiLine": false, "longFlags": false })),
        "curl -L 'http://a.vn/' -H 'A: b' -H 'Content-Type:' -d 'x!'"
    );
    assert_eq!(
        curl(&request, json!({ "quotes": "double" })),
        "curl --location \"http://a.vn/\" \\\n--header \"A: b\" \\\n--header \"Content-Type:\" \\\n--data-raw \"x\"'!'\"\""
    );
}

#[test]
fn a_command_written_for_another_terminal_reads_back_the_same() {
    let body = "{\n  \"tên\": \"Phở 'bò' %PATH% $HOME a^b & (c) !d!\"\n}";
    let request = posted(body);
    for shell in ["cmd", "powershell"] {
        let code = curl(&request, json!({ "shell": shell }));
        let read = read_curl(&code).unwrap_or_else(|error| panic!("{error:?}\n{code}"));
        let [one] = &read.requests[..] else {
            panic!("{code}")
        };
        assert_eq!(one.url, "http://a.vn/", "{code}");
        assert_eq!(one.body.text, body, "{code}");
    }
    assert!(curl(&request, json!({ "shell": "powershell" })).starts_with("curl.exe --location"));
}

#[test]
fn the_user_can_override_redirects_the_time_limit_and_spaces_in_the_body() {
    let request = posted("  x\n");
    let values = json!({ "followRedirects": "off", "timeout": 2500, "trimBody": true });
    let shown = curl(&request, values);
    assert!(!shown.contains("--location"), "{shown}");
    assert!(shown.contains("--max-time 2.5"), "{shown}");
    assert!(shown.contains("--data-raw 'x'"), "{shown}");
}

#[test]
fn indentation_follows_the_choice() {
    let Value::Object(values) = json!({ "indentType": "tab", "indentCount": 1 }) else {
        panic!()
    };
    let code = target("node-https").unwrap().write(&base(), &values).code;
    assert!(code.contains("\n\tmethod: 'GET'"), "{code}");
}

#[test]
fn a_program_frame_can_be_left_out() {
    let Value::Object(values) = json!({ "frame": false }) else {
        panic!()
    };
    for (id, frame) in [
        ("go", "func main"),
        ("java-okhttp", "class Main"),
        ("kotlin-okhttp", "fun main"),
        ("c-libcurl", "int main"),
        ("csharp-httpclient", "class Program"),
        ("objc-nsurlsession", "int main"),
    ] {
        let target = target(id).unwrap();
        assert!(
            target.write(&base(), &Map::new()).code.contains(frame),
            "{id}"
        );
        let short = target.write(&base(), &values).code;
        assert!(
            !short.contains(frame) && !short.starts_with([' ', '\t']),
            "{id}: {short}"
        );
    }
}

#[test]
fn what_a_library_cannot_do_is_reported() {
    let request = SnippetRequest {
        verify_tls: false,
        ..base()
    };
    let gaps = |id: &str| target(id).unwrap().write(&request, &Map::new()).gaps;
    assert_eq!(gaps("js-fetch"), [Gap::Insecure]);
    assert_eq!(gaps("python-http-client"), [Gap::Redirects]);
    assert_eq!(gaps("curl"), []);
}
