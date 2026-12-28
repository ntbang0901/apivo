//! Generates random collections and environments: mostly well formed, sometimes with one wrong type.

use serde_json::{Map, Value, json};

/// Punctuation of URLs, JSON, multipart and .env, plus characters that often break string slicing.
#[rustfmt::skip]
const PIECES: &[&str] = &[
    "", "a", "b", "0", "1", "443", ":", "/", "//", "?", "#", "&", "=", "@", ".", "..", "%", "%2", "%41", "%zz", "{{",
    "}}", "{{a}}", "{{a{{b}}}}", "{", "}", "[", "]", "[::1]", "http", "https://", "HTTP://", "://", "\\", "\"", "'",
    "`", "\n", "\r", "\r\n", "\t", "\0", " ", "é", "ế", "🎉", "\u{feff}", "\u{2028}", "\u{9b}", "\u{1b}[31m", ",", ";",
    "$", "export ", "token", "password", "api_key", "Content-Disposition: form-data;", "name=\"password\"", "\r\n\r\n",
    "\r\n--", "\"token\":\"", "\\u", "\\ud800", "null", "true", "-", "+", "1e5", "0x1F", "9223372036854775808",
    "18446744073709551616", "1e999", "localhost", "xn--", ":id", "|", "<", ">", "*", "(", ")", "~", "!",
];

#[rustfmt::skip]
const KEYS: &[&str] = &[
    "info", "item", "name", "id", "schema", "description", "event", "listen", "script", "exec", "type", "src", "auth",
    "variable", "request", "response", "method", "url", "raw", "host", "path", "query", "protocol", "port", "hash",
    "header", "body", "mode", "urlencoded", "formdata", "file", "graphql", "options", "key", "value", "disabled",
    "enabled", "values", "content", "basic", "variables", "collection", "environment", "globals",
];

/// splitmix64: neighbouring seeds still give very different sequences.
pub struct Random {
    state: u64,
    marks: Vec<String>,
}

impl Random {
    pub fn new(seed: u64) -> Self {
        Self {
            state: seed,
            marks: vec![],
        }
    }

    pub fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mixed = (self.state ^ (self.state >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    pub fn below(&mut self, count: usize) -> usize {
        (self.next() % count as u64) as usize
    }

    pub fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    pub fn pick<'a>(&mut self, list: &[&'a str]) -> &'a str {
        list[self.below(list.len())]
    }

    pub fn text(&mut self, most: usize) -> String {
        (0..self.below(most + 1))
            .map(|_| self.pick(PIECES))
            .collect()
    }

    fn scalar(&mut self) -> Value {
        match self.below(12) {
            0 => Value::Null,
            1 => json!(self.chance(50)),
            2 => json!(self.next()),
            3 => json!(-(self.below(1000) as i64)),
            4 => json!(self.below(1000) as f64 + 0.125),
            _ => json!(self.text(4)),
        }
    }

    pub fn anything(&mut self, depth: usize) -> Value {
        if depth == 0 || self.chance(60) {
            return self.scalar();
        }
        let count = self.below(4);
        if self.chance(50) {
            return (0..count).map(|_| self.anything(depth - 1)).collect();
        }
        let pairs = (0..count).map(|_| {
            let key = if self.chance(50) {
                self.pick(KEYS).to_owned()
            } else {
                self.text(2)
            };
            (key, self.anything(depth - 1))
        });
        Value::Object(pairs.collect())
    }

    fn odd(&mut self, good: Value) -> Value {
        if self.chance(4) {
            self.anything(2)
        } else {
            good
        }
    }

    /// The number before each key is the percentage of cases that have it. Sometimes adds a key s1post does
    /// not know, with a unique value, to check later that it survived.
    fn object<const N: usize>(&mut self, fields: [(usize, &str, Value); N]) -> Value {
        let mut map = Map::new();
        for (percent, key, value) in fields {
            if self.chance(percent) {
                map.insert(key.to_owned(), value);
            }
        }
        if self.chance(30) {
            let mark = format!("mark-{}-", self.marks.len());
            let value = match self.below(3) {
                0 => json!(mark),
                1 => json!([mark]),
                _ => json!({ "deep": mark }),
            };
            map.insert(format!("unknown{}", self.marks.len()), value);
            self.marks.push(mark);
        }
        Value::Object(map)
    }

    /// Unknown key values still present in `written`; generated but unused values do not count.
    pub fn marks_in(&self, written: &str) -> Vec<&str> {
        let marks = self.marks.iter().map(String::as_str);
        marks.filter(|mark| written.contains(mark)).collect()
    }

    fn event(&mut self) -> Value {
        let exec = match self.below(3) {
            0 => json!(self.text(3)),
            _ => json!([self.text(3), self.text(2)]),
        };
        let exec = self.odd(exec);
        let script = self.object([(100, "type", json!("text/javascript")), (100, "exec", exec)]);
        let script = if self.chance(10) {
            json!("console.log(1)")
        } else {
            script
        };
        let id = json!(self.text(2));
        let listen = json!(self.pick(&["test", "prerequest", "other"]));
        let disabled = json!(self.chance(50));
        self.object([
            (50, "id", id),
            (100, "listen", listen),
            (100, "script", script),
            (20, "disabled", disabled),
        ])
    }

    fn auth(&mut self) -> Value {
        let kind = self.pick(&[
            "basic", "bearer", "apikey", "digest", "noauth", "awsv4", "oauth2", "lạ",
        ]);
        let params = if self.chance(50) {
            let key = json!(self.pick(&["username", "password", "token", "value"]));
            let value = self.scalar();
            json!([self.object([
                (100, "key", key),
                (100, "value", value),
                (50, "type", json!("string"))
            ])])
        } else {
            json!({ "username": self.scalar(), "password": self.scalar() })
        };
        let params = self.odd(params);
        self.object([(100, "type", json!(kind)), (100, kind, params)])
    }

    fn params(&mut self) -> Value {
        let list = (0..self.below(3)).map(|_| {
            let key = json!(self.text(2));
            let value = self.scalar();
            let disabled = json!(self.chance(60));
            self.object([
                (100, "key", key),
                (85, "value", value),
                (30, "disabled", disabled),
                (30, "description", json!("mô tả")),
            ])
        });
        let list = list.collect();
        self.odd(list)
    }

    fn url(&mut self) -> Value {
        if self.chance(40) {
            return json!(self.text(6));
        }
        let raw = json!(self.text(6));
        let protocol = json!(self.pick(&["http", "https", "{{p}}", "ftp"]));
        let host = match self.below(3) {
            0 => json!(self.text(2)),
            _ => json!([self.text(1), "vn"]),
        };
        let host = self.odd(host);
        let port = json!(self.text(1));
        let path = match self.below(3) {
            0 => json!(self.text(3)),
            1 => json!([self.text(1), self.text(1)]),
            _ => json!([{ "type": "string", "value": self.text(1) }]),
        };
        let path = self.odd(path);
        let (query, variable) = (self.params(), self.params());
        let hash = json!(self.text(1));
        self.object([
            (80, "raw", raw),
            (60, "protocol", protocol),
            (70, "host", host),
            (40, "port", port),
            (70, "path", path),
            (70, "query", query),
            (30, "hash", hash),
            (40, "variable", variable),
        ])
    }

    fn body(&mut self) -> Value {
        let mode = self.pick(&[
            "raw",
            "urlencoded",
            "formdata",
            "file",
            "graphql",
            "none",
            "lạ",
        ]);
        let content = match mode {
            "raw" => json!(self.text(4)),
            "urlencoded" => self.params(),
            "formdata" => {
                let key = json!(self.text(1));
                let kind = json!(self.pick(&["text", "file", "lạ"]));
                let (name, value) = match self.below(4) {
                    0 => ("src", json!("a.txt")),
                    1 => ("src", json!(["a.txt", "b.txt"])),
                    2 => ("src", json!([])),
                    _ => ("value", self.scalar()),
                };
                json!([self.object([(100, "key", key), (100, "type", kind), (100, name, value)])])
            }
            "file" => match self.below(3) {
                0 => json!({ "src": "a.bin" }),
                1 => json!({ "content": "x" }),
                _ => json!("a.bin"),
            },
            "graphql" => {
                let query = json!(self.text(2));
                let variables = match self.below(2) {
                    0 => json!("{}"),
                    _ => json!({ "a": 1 }),
                };
                self.object([(100, "query", query), (100, "variables", variables)])
            }
            _ => self.scalar(),
        };
        let content = self.odd(content);
        let raw = self.object([(100, "language", json!("json"))]);
        let options = self.object([(100, "raw", raw)]);
        let disabled = json!(self.chance(50));
        self.object([
            (100, "mode", json!(mode)),
            (80, mode, content),
            (40, "options", options),
            (20, "disabled", disabled),
        ])
    }

    fn request(&mut self) -> Value {
        if self.chance(10) {
            return json!(self.text(5));
        }
        let method = json!(self.pick(&["GET", "POST", "{{m}}", "get", ""]));
        let url = self.url();
        let url = self.odd(url);
        let header = self.params();
        let body = self.body();
        let body = self.odd(body);
        let auth = self.auth();
        let auth = self.odd(auth);
        self.object([
            (90, "method", method),
            (95, "url", url),
            (70, "header", header),
            (60, "body", body),
            (40, "auth", auth),
            (
                20,
                "description",
                json!({ "content": "x", "type": "text/plain" }),
            ),
            (10, "proxy", json!({ "host": "a", "port": 1 })),
            (10, "certificate", json!({ "name": "a" })),
        ])
    }

    fn item(&mut self, depth: usize) -> Value {
        let id = json!(self.text(1));
        let name = json!(self.text(2));
        let event = json!([self.event()]);
        let event = self.odd(event);
        let is_folder = depth > 0 && self.chance(35);
        let auth = self.auth();
        let auth = self.odd(auth);
        let request = self.request();
        let request = self.odd(request);
        let inside: Value = match is_folder {
            true => (0..self.below(4)).map(|_| self.item(depth - 1)).collect(),
            false => Value::Null,
        };
        let (folder, leaf) = if is_folder { (100, 0) } else { (0, 100) };
        self.object([
            (50, "id", id),
            (95, "name", name),
            (20, "description", json!("mô tả")),
            (40, "event", event),
            (
                15,
                "protocolProfileBehavior",
                json!({ "followRedirects": false }),
            ),
            (15, "variable", json!([{ "key": "v", "value": 1 }])),
            (folder, "item", inside),
            (folder * 30 / 100, "auth", auth),
            (leaf * 95 / 100, "request", request),
            (
                leaf * 30 / 100,
                "response",
                json!([{ "name": "mẫu", "body": "x" }]),
            ),
        ])
    }

    pub fn collection(&mut self) -> Value {
        let name = json!(self.text(2));
        let schema = json!("https://schema.getpostman.com/json/collection/v2.0.0/collection.json");
        let info = self.object([
            (100, "name", name),
            (50, "_postman_id", json!("abc")),
            (50, "schema", schema),
        ]);
        let items: Value = (0..self.below(4)).map(|_| self.item(3)).collect();
        let event = json!([self.event()]);
        let event = self.odd(event);
        let variable = self.params();
        let auth = self.auth();
        let auth = self.odd(auth);
        self.object([
            (95, "info", info),
            (100, "item", items),
            (30, "event", event),
            (50, "variable", variable),
            (30, "auth", auth),
            (20, "protocolProfileBehavior", json!({ "strictSSL": true })),
        ])
    }

    pub fn environment(&mut self) -> Value {
        let values = (0..self.below(4)).map(|_| {
            let key = json!(self.text(2));
            let value = self.anything(2);
            let kind = json!(self.pick(&["default", "secret", "text", "any"]));
            let enabled = json!(self.chance(50));
            self.object([
                (100, "key", key),
                (100, "value", value),
                (60, "type", kind),
                (60, "enabled", enabled),
            ])
        });
        let values = values.collect();
        let name = json!(self.text(2));
        self.object([
            (100, "id", json!("e")),
            (100, "name", name),
            (100, "values", values),
        ])
    }
}
