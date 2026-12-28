use std::{fs, path::Path};

use serde_json::{Value, json};

pub struct Case {
    pub name: &'static str,
    path: &'static str,
    doc: Value,
}

impl Case {
    pub fn request(&self, base: &str) -> Value {
        let mut doc =
            json!({ "name": "Nháp", "method": "GET", "url": format!("{base}{}", self.path) });
        let own = self.doc.as_object().unwrap().clone();
        doc.as_object_mut().unwrap().extend(own);
        json!({ "doc": doc })
    }
}

pub fn write_files(root: &Path) {
    fs::create_dir_all(root.join("ảnh")).unwrap();
    fs::write(
        root.join("ảnh/con mèo.png"),
        [0x89, b'P', b'N', b'G', 0, 13, 10, 255],
    )
    .unwrap();
    fs::write(root.join("dữ liệu.bin"), (0..=255).collect::<Vec<u8>>()).unwrap();
    // The user saves the file stored in the request to disk as the note says.
    fs::write(root.join("thẻ nhớ.txt"), "nôi dung").unwrap();
}

pub const TEXT: &str =
    "{\"tên\": \"Phở 'bò' \\\"tái\\\" `x` $HOME #{1} %s \\\\n 🍜\",\n\t\"số\": 9007199254740993}";

pub fn all() -> Vec<Case> {
    let case = |name, path, doc| Case { name, path, doc };
    vec![
        case(
            "query",
            "/tìm kiếm?q=phở bò&x[]=1&x[]=2&a=%2B+b&trống&k='\"&e=🙂",
            json!({}),
        ),
        case(
            "json",
            "/json",
            json!({ "method": "POST", "body": { "type": "json", "text": TEXT } }),
        ),
        case(
            "text without a type",
            "/text",
            json!({
                "method": "PUT",
                "headers": [{ "name": "Content-Type", "value": "text/plain; charset=utf-8" }],
                "body": { "type": "text", "text": "@một\r\nhai\n" },
            }),
        ),
        case(
            "form",
            "/form",
            json!({ "method": "POST", "body": { "type": "form", "form": [
                { "name": "món", "value": "phở & bún + chả" },
                { "name": "món", "value": "@chè=1" },
                { "name": "trống", "value": "" },
                { "name": "tắt", "value": "x", "enabled": false },
            ] } }),
        ),
        case(
            "multipart",
            "/multipart",
            json!({ "method": "POST", "body": { "type": "multipart", "parts": [
                { "name": "tên", "value": "Nguyễn; \"An\"" },
                { "name": "ảnh", "type": "file", "files": ["ảnh/con mèo.png"] },
                { "name": "ghi", "value": "<b>@hai;" },
            ] } }),
        ),
        case(
            "two lines in a part",
            "/multipart",
            json!({ "method": "POST", "body": { "type": "multipart", "parts": [
                { "name": "ghi", "value": "một\nhai" },
            ] } }),
        ),
        case(
            "parts with their own names and types",
            "/multipart",
            json!({ "method": "POST", "body": { "type": "multipart", "parts": [
                { "name": "gia", "value": "{\"a\": 1}", "contentType": "application/json" },
                { "name": "gia", "value": "" },
                { "name": "ảnh", "type": "file", "files": ["ảnh/con mèo.png", "dữ liệu.bin"] },
                { "name": "ảnh", "type": "file", "files": ["dữ liệu.bin"],
                  "fileName": "mèo \"mướp\".jpg", "contentType": "image/jpeg" },
            ] } }),
        ),
        case(
            "a file kept in the request",
            "/multipart",
            json!({ "method": "POST", "body": { "type": "multipart", "parts": [
                { "name": "thẻ", "type": "file", "content": "bsO0aSBkdW5n", "fileName": "thẻ nhớ.txt" },
            ] } }),
        ),
        case(
            "form out of order",
            "/form",
            json!({ "method": "POST", "body": { "type": "form", "form": [
                { "name": "z", "value": "-1" }, { "name": "a[]", "value": "x=y;z" },
                { "name": "", "value": "không tên" }, { "name": "z", "value": "%41+\n2" },
            ] } }),
        ),
        case(
            "text that looks like a flag",
            "/text",
            json!({ "method": "POST", "body": { "type": "text", "text": "-d <x>\t" },
                "headers": [{ "name": "Content-Type", "value": "text/plain", "enabled": true }] }),
        ),
        case(
            "file",
            "/file",
            json!({ "method": "POST", "body": { "type": "file", "file": "dữ liệu.bin" } }),
        ),
        case(
            "graphql",
            "/graphql",
            json!({ "method": "POST", "body": {
                "type": "graphql", "query": "query Đơn($id: ID!) {\n  đơn(id: $id) { tên }\n}",
                "variables": "{\"id\": 9007199254740993}",
            } }),
        ),
        case("no body", "/trong", json!({ "method": "POST" })),
        case("head", "/dau", json!({ "method": "HEAD" })),
        case(
            "bearer",
            "/bearer",
            json!({ "auth": { "type": "bearer", "token": "a.b-c_1/+=" }, "headers": [
                { "name": "Cookie", "value": "a=1; b=\"2\"" }, { "name": "X-Trong", "value": "" },
            ] }),
        ),
        case(
            "headers",
            "/headers",
            json!({ "headers": [
                { "name": "X-Hai", "value": "1" }, { "name": "X-Hai", "value": "2" },
                { "name": "X-Nháy", "value": "bỏ", "enabled": false },
                { "name": "X-Dau", "value": "a 'b' \"c\" \\ $d" },
            ] }),
        ),
        case(
            "letters in a header",
            "/headers",
            json!({ "headers": [{ "name": "X-Mon", "value": "Phở bò 🍜" }] }),
        ),
        case(
            "basic",
            "/basic",
            json!({ "auth": { "type": "basic", "username": "an", "password": "mật'khẩu\"$1" } }),
        ),
        case(
            "digest",
            "/digest",
            json!({ "auth": { "type": "digest", "username": "an", "password": "kín" } }),
        ),
        case(
            "own method",
            "/purge",
            json!({ "method": "REPORT", "body": { "type": "text", "text": "xin chào" } }),
        ),
        case("delete", "/xoa", json!({ "method": "DELETE" })),
        case("follow", "/chuyen", json!({})),
        case(
            "do not follow",
            "/chuyen",
            json!({ "settings": { "followRedirects": false } }),
        ),
    ]
}
