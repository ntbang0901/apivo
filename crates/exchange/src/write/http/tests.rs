use s1post_store::{
    BodyDoc, BodyKind, CheckDoc, CollectionDoc, Doc, EnvironmentDoc, Field, FolderDoc, PartDoc,
    PartKind, RequestDoc, Scripts, SendSettings, Tree, VariableDoc,
};
use serde_json::{Value, json};

use super::*;
use crate::write::{
    Environment,
    testing::{auth, collection, folder, request, socket, text, tree, write},
};

mod details;

fn shop() -> Tree {
    let doc = CollectionDoc {
        name: "Cửa hàng".into(),
        auth: Some(auth("bearer", &[("token", "{{token}}")])),
        variables: vec![
            VariableDoc::new("base", "http://a.vn"),
            VariableDoc::new("trang", "1"),
            VariableDoc {
                value: None,
                secret: true,
                ..VariableDoc::new("token", "")
            },
        ],
        ..CollectionDoc::default()
    };
    let list = RequestDoc {
        name: "Danh sách\nđơn".into(),
        url: "{{base}}/orders/:ma".into(),
        path_params: vec![Field::new("ma", "a b")],
        params: vec![
            Field::new("page", "{{trang}}"),
            Field {
                enabled: false,
                ..Field::new("debug", "1")
            },
        ],
        headers: vec![Field::new("Accept", "application/json")],
        scripts: Scripts {
            before_request: String::new(),
            after_response: "pm.test('ổn')\n### không phải request mới".into(),
        },
        settings: SendSettings {
            follow_redirects: Some(false),
            ..SendSettings::default()
        },
        ..RequestDoc::default()
    };
    let create = RequestDoc {
        name: "Tạo".into(),
        method: "POST".into(),
        url: "{{base}}/orders".into(),
        auth: Some(auth(
            "basic",
            &[("username", "an"), ("password", "mật khẩu")],
        )),
        body: BodyDoc {
            kind: BodyKind::Json,
            text: "{\n  \"sl\": 1\n}".into(),
            ..BodyDoc::default()
        },
        ..RequestDoc::default()
    };
    let upload = RequestDoc {
        name: "Tải ảnh".into(),
        method: "POST".into(),
        url: "{{base}}/anh".into(),
        auth: Some(auth("none", &[])),
        body: BodyDoc {
            kind: BodyKind::Multipart,
            parts: vec![
                PartDoc {
                    name: "ten".into(),
                    value: "Số đỏ".into(),
                    ..PartDoc::default()
                },
                PartDoc {
                    name: "anh".into(),
                    kind: PartKind::File,
                    files: vec!["./bia.png".into()],
                    ..PartDoc::default()
                },
            ],
            ..BodyDoc::default()
        },
        ..RequestDoc::default()
    };
    let form = RequestDoc {
        name: "Đăng nhập".into(),
        method: "POST".into(),
        url: "{{base}}/login".into(),
        body: BodyDoc {
            kind: BodyKind::Form,
            form: vec![
                Field::new("user", "an & bình"),
                Field::new("pin", "{{pin}}"),
            ],
            ..BodyDoc::default()
        },
        ..RequestDoc::default()
    };
    let children = vec![
        request("r1", list),
        folder(
            "f",
            "Đơn",
            vec![request("r2", create), request("r3", upload)],
        ),
        tree(
            "g",
            Doc::Folder(FolderDoc {
                name: "Khách/VIP".into(),
                auth: Some(auth("apikey", &[("key", "X-Khoa"), ("value", "{{khoa}}")])),
                ..FolderDoc::default()
            }),
            vec![request("r4", form)],
        ),
    ];
    collection("c", doc, children)
}

fn export() -> Export {
    Export {
        workspace: "Kho".into(),
        collections: vec![shop()],
        ..Export::default()
    }
}

#[test]
fn a_collection_becomes_requests_that_http_clients_read() {
    let output = write(&Http, &export(), json!({}));
    let written = text(&output, "Cửa hàng.http");
    let expected = "\
@base = http://a.vn
@trang = 1

### Danh sách đơn
# @no-redirect
# Disabled: param debug=1
# Post-response script written for pm.*, which a .http file cannot run:
#   pm.test('ổn')
#   ### không phải request mới
GET {{base}}/orders/a%20b?page={{trang}}
Accept: application/json
Authorization: Bearer {{token}}
";
    assert!(written.starts_with(expected), "{written}");
    let create = "\
### Tạo
POST {{base}}/orders
Authorization: Basic YW46beG6rXQga2jhuql1
Content-Type: application/json

{
  \"sl\": 1
}
";
    assert!(written.contains(create), "{written}");
    let upload = "\
### Tải ảnh
POST {{base}}/anh
Content-Type: multipart/form-data; boundary=s1post-boundary

--s1post-boundary
Content-Disposition: form-data; name=\"ten\"

Số đỏ
--s1post-boundary
Content-Disposition: form-data; name=\"anh\"; filename=\"bia.png\"

< ./bia.png
--s1post-boundary--
";
    assert!(written.contains(upload), "{written}");
    let login = "\
### Đăng nhập
POST {{base}}/login
X-Khoa: {{khoa}}
Content-Type: application/x-www-form-urlencoded

user=an%20%26%20b%C3%ACnh&pin={{pin}}
";
    assert!(written.ends_with(login), "{written}");
    let private: Value = serde_json::from_str(&text(&output, PRIVATE)).unwrap();
    assert_eq!(private, json!({ "default": { "token": "" } }));
    assert_eq!(output, write(&Http, &export(), json!({})));
}

#[test]
fn folders_can_have_their_own_file_and_environments_win_over_collection_variables() {
    let mut export = export();
    export.environments = vec![Environment {
        id: "e".into(),
        doc: EnvironmentDoc {
            name: "Thử".into(),
            variables: vec![
                VariableDoc::new("base", "http://thu.vn"),
                VariableDoc {
                    secret: true,
                    ..VariableDoc::new("pin", "1234")
                },
            ],
            ..EnvironmentDoc::default()
        },
        chosen: true,
    }];
    let output = write(&Http, &export, json!({ "split": "folder" }));
    let paths: Vec<&str> = output.files.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "Cửa hàng.http",
            "Cửa hàng/Đơn.http",
            "Cửa hàng/Khách-VIP.http",
            PUBLIC,
            PRIVATE,
        ]
    );
    // An `@` line in the file beats the environment, so a variable the environment also has is not written there.
    let root = text(&output, "Cửa hàng.http");
    assert!(root.starts_with("@trang = 1\n"), "{root}");
    let public: Value = serde_json::from_str(&text(&output, PUBLIC)).unwrap();
    assert_eq!(public, json!({ "Thử": { "base": "http://thu.vn" } }));
    let private: Value = serde_json::from_str(&text(&output, PRIVATE)).unwrap();
    assert_eq!(private, json!({ "Thử": { "token": "", "pin": "1234" } }));

    let output = write(&Http, &export, json!({ "variables": "envFile" }));
    assert!(!text(&output, "Cửa hàng.http").contains("@trang"));
    let public: Value = serde_json::from_str(&text(&output, PUBLIC)).unwrap();
    assert_eq!(
        public,
        json!({ "Thử": { "trang": "1", "base": "http://thu.vn" } })
    );
}

#[test]
fn what_an_http_file_cannot_do_is_named() {
    let output = write(&Http, &export(), json!({}));
    let says = |item: &str, part: &str| {
        let found = output
            .omissions
            .iter()
            .any(|one| one.item == item && one.note.text().contains(part));
        assert!(found, "{item}: missing “{part}” in {:#?}", output.omissions);
    };
    says("r1", "script");
    says("r3", "./bia.png");
}

#[test]
fn values_in_environment_files_are_flagged_for_the_reader_that_skips_them() {
    let flagged = |export: &Export| -> Vec<String> {
        let output = write(&Http, export, json!({}));
        let notes = output.omissions.iter();
        let ours = notes.filter(|one| one.note.text().contains("rest-client.environmentVariables"));
        ours.map(|one| one.item.clone()).collect()
    };
    let inline = CollectionDoc {
        name: "C".into(),
        variables: vec![VariableDoc::new("base", "http://a.vn")],
        ..CollectionDoc::default()
    };
    let mut export = Export {
        collections: vec![collection("c", inline, vec![])],
        ..Export::default()
    };
    assert_eq!(flagged(&export), Vec::<String>::new());

    export.environments = vec![Environment {
        id: "e".into(),
        doc: EnvironmentDoc {
            name: "Thử".into(),
            variables: vec![VariableDoc::new("khoa", "1")],
            ..EnvironmentDoc::default()
        },
        chosen: true,
    }];
    export.globals = Some(EnvironmentDoc {
        variables: vec![VariableDoc {
            secret: true,
            ..VariableDoc::new("pin", "")
        }],
        ..EnvironmentDoc::default()
    });
    assert_eq!(flagged(&export), ["globals", "e"]);
}

#[test]
fn environments_and_globals_say_what_a_reader_will_not_understand() {
    let export = Export {
        environments: vec![Environment {
            id: "e".into(),
            doc: EnvironmentDoc {
                name: "Thử".into(),
                variables: vec![VariableDoc::new("khoa", "{{vault:Khóa}}")],
                ..EnvironmentDoc::default()
            },
            chosen: true,
        }],
        globals: Some(EnvironmentDoc {
            variables: vec![VariableDoc::new("ma", "{{?Mã}}")],
            ..EnvironmentDoc::default()
        }),
        ..Export::default()
    };
    let output = write(&Http, &export, json!({}));
    let said: Vec<(&str, bool)> = output
        .omissions
        .iter()
        .filter(|one| !one.note.text().contains("rest-client.environmentVariables"))
        .map(|one| {
            let text = one.note.text();
            let named = text.contains("{{vault:Khóa}}") || text.contains("{{?Mã}}");
            (one.item.as_str(), named)
        })
        .collect();
    assert_eq!(said, [("e", true), ("globals", true)]);
}

#[test]
fn a_name_that_an_at_line_cannot_hold_goes_to_the_environment_file() {
    let doc = CollectionDoc {
        name: "C".into(),
        variables: vec![
            VariableDoc::new("mã khách", "7"),
            VariableDoc::new("a=b", "8"),
            VariableDoc::new("thường", "9"),
        ],
        ..CollectionDoc::default()
    };
    let call = RequestDoc {
        name: "Xem".into(),
        url: "http://a.vn/{{mã khách}}".into(),
        ..RequestDoc::default()
    };
    let export = Export {
        collections: vec![collection("c", doc, vec![request("r", call)])],
        ..Export::default()
    };
    let output = write(&Http, &export, json!({}));
    let written = text(&output, "C.http");
    assert!(written.starts_with("@thường = 9\n\n###"), "{written}");
    // Spaces in a variable name must stay, while outside braces they are encoded since they cut the request line.
    assert!(
        written.contains("GET http://a.vn/{{mã khách}}\n"),
        "{written}"
    );
    let public: Value = serde_json::from_str(&text(&output, PUBLIC)).unwrap();
    assert_eq!(
        public,
        json!({ "default": { "mã khách": "7", "a=b": "8" } })
    );
}

#[test]
fn check_rows_become_readable_comments_instead_of_generated_code() {
    let rows = vec![
        CheckDoc::new("status", "", "equals", "200"),
        CheckDoc {
            enabled: false,
            ..CheckDoc::new("json", "$.id", "exists", "")
        },
    ];
    let doc = CollectionDoc {
        name: "Kho".into(),
        checks: rows.clone(),
        ..CollectionDoc::default()
    };
    let list = RequestDoc {
        name: "Xem".into(),
        url: "https://a.vn".into(),
        scripts: Scripts {
            before_request: String::new(),
            after_response: "pm.test('ổn')".into(),
        },
        checks: rows.clone(),
        ..RequestDoc::default()
    };
    let only_rows = RequestDoc {
        name: "Chỉ có bảng".into(),
        url: "https://a.vn/b".into(),
        checks: rows,
        ..RequestDoc::default()
    };
    let export = Export {
        collections: vec![collection(
            "c",
            doc,
            vec![request("r1", list), request("r2", only_rows)],
        )],
        ..Export::default()
    };
    let output = write(&Http, &export, json!({}));
    let file = text(&output, &output.files[0].path);
    let table = "# Post-response checks, which a .http file cannot run:\n\
                 #   Status code equals 200\n\
                 #   (disabled) $.id exists\n";
    assert!(
        file.contains(&format!("#   pm.test('ổn')\n{table}")),
        "{file}"
    );
    assert_eq!(file.matches(table).count(), 2, "{file}");
    assert_eq!(file.matches("script written for pm.*").count(), 1, "{file}");
    assert!(!file.contains("s1post:checks"), "{file}");
    let notes: Vec<(&str, &str)> = output
        .omissions
        .iter()
        .map(|one| {
            let kind = match one.note {
                OmissionNote::SharedChecks => "bảng chung",
                OmissionNote::RequestChecks => "bảng",
                OmissionNote::RequestScripts => "script",
                _ => "khác",
            };
            (one.item.as_str(), kind)
        })
        .collect();
    assert_eq!(
        notes,
        [
            ("c", "bảng chung"),
            ("r1", "script"),
            ("r1", "bảng"),
            ("r2", "bảng"),
        ]
    );
}

#[test]
fn a_websocket_stays_out_of_the_file_and_is_named() {
    let shown = RequestDoc {
        name: "Xem".into(),
        url: "https://a.vn".into(),
        ..RequestDoc::default()
    };
    let doc = CollectionDoc {
        name: "Kho".into(),
        ..CollectionDoc::default()
    };
    let export = Export {
        collections: vec![collection(
            "c",
            doc,
            vec![socket("ws"), request("r", shown)],
        )],
        ..Export::default()
    };
    let output = write(&Http, &export, json!({}));
    assert_eq!(output.files.len(), 1, "{:?}", output.files);
    let file = text(&output, &output.files[0].path);
    assert!(
        file.contains("https://a.vn") && !file.contains("gia.vn"),
        "{file}"
    );
    let note = OmissionNote::ItemNotWritten {
        kind: "WebSocket".into(),
    };
    assert_eq!(
        output.omissions,
        [Omission {
            item: "ws".into(),
            note
        }]
    );
    assert!(!Http.holds(&socket("ws").doc, "/url"));
}
