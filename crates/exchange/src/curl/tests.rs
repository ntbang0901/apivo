use serde_json::{Value, json};

use super::{Curl, read_curl};
use crate::{Alone, Chosen, Format, Source, Unreadable, formats};

/// The parts of a request that have content, except the name.
fn one(text: &str) -> Value {
    let found = read_curl(text).unwrap_or_else(|error| panic!("{text}\n{error:?}"));
    assert_eq!(found.requests.len(), 1, "{text}");
    brief(&found.requests[0])
}

fn brief(doc: &s1post_store::RequestDoc) -> Value {
    let mut doc = serde_json::to_value(doc).unwrap();
    let doc = doc.as_object_mut().unwrap();
    let blank = |value: &Value| {
        value.is_null()
            || *value == json!([])
            || *value == json!("")
            || value.as_object().is_some_and(|map| map.is_empty())
    };
    doc.remove("name");
    for key in ["body", "settings", "scripts"] {
        if let Some(inner) = doc.get_mut(key).and_then(Value::as_object_mut) {
            inner.retain(|_, value| !blank(value));
        }
    }
    if doc["body"] == json!({ "type": "none" }) {
        doc.remove("body");
    }
    doc.retain(|_, value| !blank(value));
    for key in ["params", "headers", "pathParams"] {
        if let Some(rows) = doc.get_mut(key) {
            *rows = rows
                .as_array()
                .unwrap()
                .iter()
                .map(|row| json!([row["name"], row["value"]]))
                .collect();
        }
    }
    if let Some(parts) = doc.get_mut("body").and_then(|body| body.get_mut("parts")) {
        for part in parts.as_array_mut().unwrap() {
            let part = part.as_object_mut().unwrap();
            part.remove("enabled");
            part.retain(|_, value| !blank(value) && value != "text");
        }
    }
    if let Some(form) = doc.get_mut("body").and_then(|body| body.get_mut("form")) {
        let rows = form.as_array().unwrap().iter();
        *form = rows.map(|row| json!([row["name"], row["value"]])).collect();
    }
    Value::Object(doc.clone())
}

fn notes(text: &str) -> Vec<String> {
    let found = read_curl(text).unwrap();
    found.notes.into_iter().map(|note| note.text).collect()
}

fn fails(text: &str) -> Unreadable {
    read_curl(text).expect_err(text)
}

#[test]
fn every_way_of_quoting_gives_the_same_request() {
    let expected = json!({
        "method": "POST", "url": "https://a.vn/sach",
        "headers": [["X-A", "một \"hai\""]],
        "body": { "type": "json", "text": "{\"tên\": \"Dế Mèn\"}" },
    });
    for text in [
        r#"curl https://a.vn/sach -H 'X-A: một "hai"' -H 'Content-Type: application/json' -d '{"tên": "Dế Mèn"}'"#,
        r#"$ curl "https://a.vn/sach" -H "X-A: một \"hai\"" -H Content-Type:\ application/json -d "{\"tên\": \"Dế Mèn\"}""#,
        "  curl 'https://a.vn/sach' \\\n  -H 'X-A: một \"hai\"' \\  \n  -H 'Content-Type: application/json' \\\r\n  --data-raw $'{\"t\\u00ean\": \"D\\xe1\\xba\\xbf Mèn\"}'\n",
        "curl ^\"https://a.vn/sach^\" ^\n  -H ^\"X-A: một ^\\^\"hai^\\^\"^\" ^\n  -H ^\"Content-Type: application/json^\" ^\n  --data-raw ^\"^{^\\^\"tên^\\^\": ^\\^\"Dế Mèn^\\^\"^}^\"",
        "curl.exe -H \"X-A: một \\\"hai\\\"\" -H \"Content-Type: application/json\" -d \"{\\\"tên\\\": \\\"Dế Mèn\\\"}\" https://a.vn/sach",
        "PS C:\\Users\\an> curl.exe 'https://a.vn/sach' `\n -H 'X-A: một \"hai\"' `\n -H 'Content-Type: application/json' -d '{\\\"tên\\\": \\\"Dế Mèn\\\"}'",
        "curl “https://a.vn/sach” -H ‘X-A: một \"hai\"’ -H ‘Content-Type: application/json’ -d '{\"tên\": \"Dế Mèn\"}'",
        "curl https://a.vn/sach -H 'X-A: một \"hai\"' --json '{\"tên\": ' --json '\"Dế Mèn\"}' -H 'Accept:'",
    ] {
        let mut found = one(text);
        found.as_object_mut().unwrap().remove("settings");
        if found["headers"].as_array().unwrap().len() > 1 {
            found["headers"].as_array_mut().unwrap().truncate(1);
        }
        assert_eq!(found, expected, "{text}");
    }
}

#[test]
fn lines_inside_a_value_do_not_change_how_the_command_is_read() {
    for text in [
        "curl https://a.vn/x \\\n  -H 'Content-Type: application/json' \\\n  --data '{\"t\":\"một `\nhai ^\n\"}'",
        "curl https://a.vn/x -H 'Content-Type: application/json' -d '{\"t\":\"một `\nhai ^\n\"}'",
    ] {
        let found = one(text);
        assert_eq!(
            found["body"]["text"], "{\"t\":\"một `\nhai ^\n\"}",
            "{text}"
        );
        assert_eq!(found["url"], "https://a.vn/x");
    }
    let pattern = one(r#"curl https://a.vn/x --data-raw 'x: ^"a"'"#);
    assert_eq!(pattern["body"]["text"], "x: ^\"a\"");
    let download = one("curl -L \\\n  'https://a.vn/curl.exe?a=1'");
    assert_eq!(download["url"], "https://a.vn/curl.exe");
}

#[test]
fn what_surrounds_a_command_in_a_terminal_is_skipped() {
    for text in [
        "\u{feff}curl a.vn/1",
        "an@may ~ % curl a.vn/1",
        "an@may:~/kho$ curl a.vn/1",
        "root@may:/# curl a.vn/1",
        "an@may ~/curl % curl a.vn/1",
        "➜  kho git:(main) ✗ curl a.vn/1",
        "for i in 1 2; do curl a.vn/1; done",
    ] {
        let found = read_curl(text).unwrap_or_else(|error| panic!("{text}: {error}"));
        assert_eq!(found.requests[0].url, "a.vn/1", "{text}");
    }
    // A blank to fill in as written in documentation, not a file to read.
    let found = one("curl https://a.vn/don/<id>/x -u <ten>:<khoa> -o ra.json");
    assert_eq!(found["url"], "https://a.vn/don/<id>/x");
    assert_eq!(found["auth"]["password"], "<khoa>");
}

#[test]
fn what_devtools_copies_can_be_read() {
    let chrome = r#"curl 'https://a.vn/tim?q=s%C3%A1ch&loc\[\]=1' \
  -H 'accept: application/json' \
  -H 'content-type: application/x-www-form-urlencoded; charset=UTF-8' \
  -b 'sid=1; ten=an' \
  -H $'x-la: it\'s\u0021' \
  --data-raw 'a=1&b=x+y%26z' \
  --insecure"#;
    assert_eq!(
        one(chrome),
        json!({
            "method": "POST", "url": "https://a.vn/tim",
            "params": [["q", "s%C3%A1ch"], ["loc[]", "1"]],
            "headers": [
                ["accept", "application/json"],
                ["content-type", "application/x-www-form-urlencoded; charset=UTF-8"],
                ["x-la", "it's!"],
                ["Cookie", "sid=1; ten=an"],
            ],
            "body": { "type": "form", "form": [["a", "1"], ["b", "x y&z"]] },
            "settings": { "verifyTls": false },
        })
    );
    let windows = "curl ^\"https://a.vn/x?a=1^&b=50^%^25^\" ^\n  --data-raw ^\"d^òng 1^\n\nd^òng 2^\" ^\n  -H ^\"Content-Type: text/plain^\"";
    assert_eq!(
        one(windows),
        json!({
            "method": "POST", "url": "https://a.vn/x",
            "params": [["a", "1"], ["b", "50%25"]],
            "body": { "type": "text", "text": "dòng 1\ndòng 2" },
        })
    );
    let safari = "curl 'https://a.vn/x' \\\n-X 'PUT' \\\n-H 'Content-Length: 7' \\\n-H 'Content-Type: application/json' \\\n--data-binary '{\"n\": 9007199254740993}'";
    assert_eq!(
        one(safari),
        json!({
            "method": "PUT", "url": "https://a.vn/x",
            "body": { "type": "json", "text": "{\"n\": 9007199254740993}" },
        })
    );
}

#[test]
fn a_form_copied_as_raw_text_becomes_editable_parts() {
    let text = r#"curl 'https://a.vn/anh' -H 'content-type: multipart/form-data; boundary=----Web1' --data-raw $'------Web1\r\nContent-Disposition: form-data; name="ten"\r\n\r\nAn\r\n------Web1\r\nContent-Disposition: form-data; name="anh"; filename="a.png"\r\nContent-Type: image/png\r\n\r\n\r\n------Web1--\r\n'"#;
    assert_eq!(
        one(text)["body"],
        json!({ "type": "multipart", "parts": [
            { "name": "ten", "value": "An" },
            { "name": "anh", "type": "file", "contentType": "image/png", "fileName": "a.png" },
        ] })
    );
    assert_eq!(
        notes(text),
        ["pick file a.png again for part \"anh\", because the command does not carry the file"]
    );
}

#[test]
fn line_breaks_inside_a_copied_part_are_kept() {
    let text = r#"curl a.vn -H 'content-type: multipart/form-data; boundary=B' --data-raw $'--B\r\nContent-Disposition: form-data; name="a"\r\n\r\nmột\r\nhai\n\r\n--B--\r\n'"#;
    assert_eq!(one(text)["body"]["parts"][0]["value"], "một\r\nhai\n");
}

#[test]
fn many_commands_can_be_pasted_at_once() {
    let text = "# Lấy sách\n$ curl -s https://a.vn/1 | jq .items\n\ncurl https://a.vn/2 && echo xong\n\
                cd /tmp\nTOKEN=a curl https://a.vn/3 > ra.json 2>/dev/null; curl https://a.vn/4 \\\n# hết\n";
    let found = read_curl(text).unwrap();
    let urls: Vec<_> = found.requests.iter().map(|one| &one.url).collect();
    assert_eq!(
        urls,
        [
            "https://a.vn/1",
            "https://a.vn/2",
            "https://a.vn/3",
            "https://a.vn/4"
        ]
    );
    let told: Vec<_> = found
        .notes
        .iter()
        .map(|note| format!("{}: {}", note.place, note.text))
        .collect();
    assert_eq!(
        told,
        [
            "command 1: did not run what follows: | jq",
            "command 2: did not run what follows: && echo",
            "command 2: skipped line 5: cd is not a curl command",
            "command 3: output is not written to file ra.json; after sending, save the response from the response pane",
        ]
    );
    // One command can also be several requests.
    let found = read_curl("curl a.vn/1 a.vn/2 -d x=1 --next -u an:1 a.vn/3").unwrap();
    let all: Vec<_> = found.requests.iter().map(brief).collect();
    assert_eq!(all[1]["url"], "a.vn/2");
    assert_eq!(all[1]["method"], "POST");
    assert_eq!(all[2]["method"], "GET");
    assert_eq!(all[2]["auth"]["type"], "basic");
}

#[test]
fn flags_can_be_joined_shortened_or_written_with_an_equals_sign() {
    assert_eq!(
        one("curl -sSLkXPATCH -HAccept:x -da=1 --user-ag thử --max-time=1.5 a.vn"),
        json!({
            "method": "PATCH", "url": "a.vn",
            "headers": [["Accept", "x"], ["User-Agent", "thử"]],
            "body": { "type": "form", "form": [["a", "1"]] },
            "settings": { "verifyTls": false, "followRedirects": true, "timeoutMs": 1500 },
        })
    );
    let error = fails("curl --data-u x a.vn --re b");
    assert!(error.message.contains("--re is too short"), "{error}");
    assert_eq!(
        fails("curl a.vn -H").message,
        "-H must be followed by a value"
    );
    assert_eq!(
        notes("curl --la-lam 1 a.vn"),
        ["unknown flag --la-lam, ignored"]
    );
    assert_eq!(
        one("curl --no-location --no-silent a.vn"),
        json!({ "method": "GET", "url": "a.vn" })
    );
}

#[test]
fn data_flags_follow_curl() {
    let body = |text: &str| one(&format!("curl a.vn {text}"))["body"].clone();
    assert_eq!(
        body("-d a=1 -d 'b=c d' --data-urlencode 'ghi chú=50% & hơn' --data-raw c=@x"),
        json!({ "type": "form", "form": [["a", "1"], ["b", "c d"], ["ghi chú", "50% & hơn"], ["c", "@x"]] })
    );
    let raw = one("curl a.vn -d 'xin chào' --data-urlencode '=a b'");
    assert_eq!(
        raw["body"],
        json!({ "type": "text", "text": "xin chào&a+b" })
    );
    assert_eq!(
        raw["headers"],
        json!([["Content-Type", "application/x-www-form-urlencoded"]])
    );
    // It has an equals sign but is not a form: re-encoded the server could not read it.
    for text in [
        "cpu,host=a value=0.64 1434055562",
        "<a x=\"1\">b</a>",
        "một=1\nhai=2",
    ] {
        assert_eq!(
            body(&format!("--data-binary '{text}'")),
            json!({ "type": "text", "text": text })
        );
    }
    // The command forgot the type: send exactly as curl does, but tell the user.
    let json = r#"curl a.vn -d '{"a":"b=c"}'"#;
    assert_eq!(
        one(json)["body"],
        json!({ "type": "json", "text": "{\"a\":\"b=c\"}" })
    );
    assert_eq!(one(json)["headers"][0][0], "Content-Type");
    assert!(notes(json)[0].contains("has no Content-Type"));
    assert_eq!(body("-d ''"), Value::Null);
    assert_eq!(one("curl a.vn -d ''")["method"], "POST");
    let file = one("curl a.vn -H 'content-type: application/json' -d @/tmp/a.json");
    assert_eq!(
        file["body"],
        json!({ "type": "file", "file": "/tmp/a.json" })
    );
    assert_eq!(
        one("curl a.vn -H 'Content-Type: application/vnd.api+json' -d '{}'")["body"]["type"],
        "json"
    );
    assert_eq!(body("-H 'content-type: text/xml' -d '<a/>'")["type"], "xml");
}

#[test]
fn data_can_go_into_the_url() {
    let found =
        one("curl -G 'a.vn/tim?x=1#cuoi' -d y=2 --data-urlencode 'q=Dế Mèn & 1+1' --url-query z=3");
    assert_eq!(found["method"], "GET");
    assert_eq!(found["url"], "a.vn/tim#cuoi");
    assert_eq!(
        found["params"],
        json!([
            ["x", "1"],
            ["z", "3"],
            ["y", "2"],
            ["q", "Dế Mèn %26 1%2B1"]
        ])
    );
    assert_eq!(found["body"], Value::Null);
    assert_eq!(
        notes("curl -G a.vn -d @loc.txt"),
        ["could not put the content of file loc.txt into the address; add it to params yourself"]
    );
    let kept = one("curl -X GET a.vn -d a=1");
    assert_eq!(kept["settings"]["alwaysSendBody"], true);
}

#[test]
fn form_parts_keep_their_file_type_and_name() {
    let text = r#"curl a.vn -H 'Content-Type: multipart/form-data' -F 'a=1;type=text/plain;charset=utf-8' -F 'anh=@"/t/a;b.png",/t/c.png;type=image/png;filename=y.png' --form-string 'c=@x;type=y'"#;
    assert_eq!(
        one(text),
        json!({
            "method": "POST", "url": "a.vn",
            "body": { "type": "multipart", "parts": [
                { "name": "a", "value": "1", "contentType": "text/plain;charset=utf-8" },
                { "name": "anh", "type": "file", "files": ["/t/a;b.png", "/t/c.png"], "contentType": "image/png", "fileName": "y.png" },
                { "name": "c", "value": "@x;type=y" },
            ] },
        })
    );
    assert_eq!(
        fails("curl a.vn -F abc").message,
        "form part \"abc\" is missing ="
    );
}

#[test]
fn uploading_a_file() {
    assert_eq!(
        one("curl -T /tmp/a.zip https://a.vn/kho/"),
        json!({
            "method": "PUT", "url": "https://a.vn/kho/a.zip",
            "body": { "type": "file", "file": "/tmp/a.zip" },
            "settings": { "hiddenHeaders": ["content-type"] },
        })
    );
    assert_eq!(one("curl -T a.zip https://a.vn/x")["url"], "https://a.vn/x");
    assert_eq!(
        notes("curl -T a.zip https://a.vn/x"),
        ["file a.zip is looked up in the workspace folder; if it is elsewhere, pick it again"]
    );
}

#[test]
fn logins_go_to_the_auth_section() {
    let auth = |text: &str| one(&format!("curl https://a.vn/x {text}"))["auth"].clone();
    let basic = json!({ "type": "basic", "username": "an", "password": "m:k" });
    assert_eq!(auth("-u an:m:k"), basic);
    assert_eq!(auth("-H 'authorization: Basic YW46bTpr'"), basic);
    assert_eq!(one("curl https://an:m%3Ak@a.vn/x")["auth"], basic);
    assert_eq!(one("curl https://an:m%3Ak@a.vn/x")["url"], "https://a.vn/x");
    assert_eq!(
        auth("-H 'Authorization: Bearer abc' -u an:1"),
        json!({ "type": "bearer", "token": "abc" })
    );
    assert_eq!(auth("--oauth2-bearer abc")["token"], "abc");
    assert_eq!(auth("--digest -u an:1")["type"], "digest");
    assert_eq!(
        auth("--ntlm -u 'CTY\\an:1'"),
        json!({ "type": "ntlm", "username": "an", "password": "1", "domain": "CTY" })
    );
    assert_eq!(
        one("curl https://s3.ap-1.amazonaws.com/x --aws-sigv4 aws:amz -u khoa:kin")["auth"],
        json!({ "type": "awsv4", "accessKey": "khoa", "secretKey": "kin", "region": "ap-1", "service": "s3" })
    );
    assert_eq!(
        auth("--aws-sigv4 aws:amz:us-1:sqs -u a:b")["service"],
        "sqs"
    );
    // A type the app has no fields for keeps the header as is.
    assert_eq!(
        one("curl a.vn -H 'Authorization: Token abc'"),
        json!({ "method": "GET", "url": "a.vn", "headers": [["Authorization", "Token abc"]] })
    );
    assert_eq!(
        notes("curl -u an a.vn"),
        ["the command has no password; enter it in the Authorization settings"]
    );
}

#[test]
fn notes_never_repeat_what_may_be_a_secret() {
    assert_eq!(
        notes("TOKEN=khoa-rieng\ncurl -u khoa-rieng a.vn"),
        [
            "skipped line 1: TOKEN is not a curl command",
            "the command has no password; enter it in the Authorization settings"
        ]
    );
}

#[test]
fn headers_can_be_empty_or_left_out() {
    assert_eq!(
        one(
            "curl a.vn -H 'X-Trống;' -H 'User-Agent:' -H 'X-A: b:c' -e http://b.vn -r 0-9 -b a=1 -b b=2 -b kho.txt"
        ),
        json!({
            "method": "GET", "url": "a.vn",
            "headers": [["X-Trống", ""], ["X-A", "b:c"], ["Referer", "http://b.vn"], ["Range", "bytes=0-9"], ["Cookie", "a=1; b=2"]],
            "settings": { "hiddenHeaders": ["user-agent"] },
        })
    );
}

#[test]
fn a_cookie_header_wins_over_the_cookie_flag() {
    assert_eq!(
        one("curl a.vn -b b=2 -H 'Cookie: a=1'")["headers"],
        json!([["Cookie", "a=1"]])
    );
}

#[test]
fn shell_values_become_variables_or_stay_as_text() {
    let text =
        r#"curl "$HOST/x/$(date +'%Y)')" -H "Authorization: Bearer ${TOKEN}" -H 'X-A: $GIU'"#;
    let found = one(text);
    assert_eq!(found["url"], "{{HOST}}/x/$(date +'%Y)')");
    assert_eq!(found["auth"]["token"], "{{TOKEN}}");
    assert_eq!(found["headers"], json!([["X-A", "$GIU"]]));
    assert_eq!(
        notes(text),
        [
            "$HOST became the variable {{HOST}}; give it a value before sending",
            "the app does not run $(date +'%Y)'); replace it with the real value",
            "$TOKEN became the variable {{TOKEN}}; give it a value before sending",
        ]
    );
    assert_eq!(
        one("curl.exe \"$env:HOST/x\" -H 'A: b'")["url"],
        "{{HOST}}/x"
    );
}

#[test]
fn a_body_can_come_from_the_lines_below() {
    let text = "curl a.vn --json @- <<'EOF'\n{\n  \"a\": \"$b\"\n}\nEOF\ncurl a.vn/2";
    let found = read_curl(text).unwrap();
    assert_eq!(found.requests[0].body.text, "{\n  \"a\": \"$b\"\n}\n");
    assert_eq!(found.requests[1].url, "a.vn/2");
    let filled = one("curl a.vn --json @- <<-EOF\n\t{\"a\": \"$b \\\"x\\\"\"}\n\tEOF");
    assert_eq!(filled["body"]["text"], "{\"a\": \"{{b}} \\\"x\\\"\"}\n");
    assert_eq!(
        one("curl a.vn -d @- <<< a=1")["body"]["form"],
        json!([["a", "1"]])
    );
    assert_eq!(
        one("curl a.vn --data-binary @- < /t/x.bin")["body"]["file"],
        "/t/x.bin"
    );
    assert_eq!(
        notes("cat x | curl a.vn -d @-"),
        [
            "skipped line 1: cat is not a curl command",
            "the body comes from the output of another command; fill it in yourself"
        ]
    );
}

#[test]
fn addresses_written_loosely_are_understood() {
    let found = one("curl https://a.vn/x?a=1&b=2 -H 'A: b'");
    assert_eq!(found["params"], json!([["a", "1"], ["b", "2"]]));
    assert_eq!(found["headers"], json!([["A", "b"]]));
    assert_eq!(
        one("curl a.vn/don/:id/x")["pathParams"],
        json!([["id", ""]])
    );
    assert_eq!(one("curl 'http://[::1]:80/x'")["url"], "http://[::1]:80/x");
    assert!(notes("curl 'a.vn/[1-3]'")[0].contains("pattern"));
    assert_eq!(notes("curl -g 'a.vn/[1-3]'"), Vec::<String>::new());
    assert_eq!(notes("curl '{{host}}/x'"), Vec::<String>::new());
    assert_eq!(
        read_curl("curl https://a.vn/v1/s%C3%A1ch/?a=1")
            .unwrap()
            .requests[0]
            .name,
        "/v1/sách"
    );
    assert_eq!(
        read_curl("curl https://a.vn/").unwrap().requests[0].name,
        "a.vn"
    );
}

#[test]
fn what_cannot_be_read_says_where() {
    let error = fails("curl a.vn \\\n  -H 'X: 1");
    assert_eq!(error.at, Some((2, 6)));
    assert!(error.message.contains("quote"), "{error}");
    assert_eq!(fails("curl \"a.vn/$(x\"").at, Some((1, 12)));
    assert_eq!(fails("wget a.vn").message, "no curl command found");
    assert_eq!(fails("curl -s").message, "the curl command has no address");
    assert!(
        fails("curl là một chương trình")
            .message
            .contains("no address found")
    );
    assert!(fails("curl ftp://a.vn/x").message.contains("ftp://"));
    assert_eq!(fails("curl ''").message, "the curl command has no address");
    // One broken command does not lose the others.
    let found = read_curl("curl -s\ncurl a.vn").unwrap();
    assert_eq!(found.requests.len(), 1);
    assert_eq!(found.notes[0].place, "command 1");
}

#[test]
fn missing_features_are_told() {
    let told = notes(
        "curl a.vn -x http://an:bimat1@p:8080 --cacert ca.pem --resolve a:1:2 --limit-rate 1k -o x -v --compressed",
    );
    assert_eq!(told.len(), 4, "{told:?}");
    assert!(told[0].starts_with("ignored --proxy"));
    assert!(!told.concat().contains("bimat1"));
}

#[test]
fn the_import_dialog_recognizes_a_command() {
    let source = |text: &'static str| Source {
        name: "",
        bytes: text.as_bytes(),
    };
    for text in [
        "curl https://a.vn",
        "\n # ghi chú\n  $ curl -s a.vn",
        "curl \\\n a.vn",
        "/usr/bin/curl a.vn",
        "PS C:\\> curl.exe a.vn",
    ] {
        assert!(Curl.recognizes(&source(text)), "{text}");
    }
    for text in [
        "",
        "curl",
        "{\"curl\": 1}",
        "openapi: 3.0.0\ninfo:\n  title: curl x",
        "DIR=C:\\data\\\nKEY=1",
    ] {
        assert!(!Curl.recognizes(&source(text)), "{text}");
    }
    let format = |text: &'static str| {
        let mut found = formats().iter().filter(|one| one.recognizes(&source(text)));
        found.next().map(|one| one.id())
    };
    assert_eq!(format("TOKEN=abc curl https://a.vn"), Some("curl"));
    assert_eq!(format("DIR=C:\\data\\\nKEY=1"), Some("dotenv"));
    let values = serde_json::Map::new();
    let bundle = Curl
        .read(
            &source("\u{feff}curl a.vn"),
            &Chosen::new(&[], &values),
            &Alone,
        )
        .unwrap();
    assert_eq!(bundle.requests[0].name, "a.vn");
}
