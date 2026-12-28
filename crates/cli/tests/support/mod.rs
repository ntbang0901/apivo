//! Runs the real program in an empty folder, talking to a real server.
#![allow(dead_code)]

pub mod monitors;

use std::{
    fs,
    io::Write,
    path::PathBuf,
    process::{Command, Output, Stdio},
};

use s1post_testkit::Server;
use serde_json::{Value, json};
use tempfile::TempDir;

pub struct Place {
    pub dir: TempDir,
    pub server: Server,
}

#[derive(Debug)]
pub struct Ran {
    pub code: i32,
    pub out: String,
    pub err: String,
}

impl Ran {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.out).unwrap_or_else(|error| panic!("{error}: {self:?}"))
    }

    /// Fails the test with everything printed when the exit code is not the expected one.
    pub fn exits(self, code: i32) -> Self {
        assert_eq!(self.code, code, "{}\n{}", self.out, self.err);
        self
    }
}

impl From<Output> for Ran {
    fn from(output: Output) -> Self {
        let text = |bytes| String::from_utf8(bytes).unwrap();
        Self {
            code: output.status.code().unwrap_or(-1),
            out: text(output.stdout),
            err: text(output.stderr),
        }
    }
}

impl Place {
    pub fn new() -> Self {
        Self::with(json!({}))
    }

    /// The server's reply table, see `Server::with_replies`.
    pub fn with(replies: Value) -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
            server: Server::with_replies(&replies),
        }
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    /// Writes a file. A JSON object is written as JSON text.
    pub fn file(&self, name: &str, content: impl Into<Value>) {
        let content: Value = content.into();
        let text = content.as_str().map_or(content.to_string(), str::to_owned);
        fs::write(self.path(name), text).unwrap();
    }

    /// Writes `c.json`. Variable `{{base}}` is the server URL.
    pub fn collection(&self, items: Value) {
        self.named("c.json", "C", items);
    }

    pub fn named(&self, file: &str, name: &str, items: Value) {
        let base = [json!({"key": "base", "value": self.server.url("")})];
        self.file(
            file,
            json!({"info": {"name": name}, "variable": base, "item": items}),
        );
    }

    pub fn read(&self, name: &str) -> String {
        fs::read_to_string(self.path(name)).unwrap_or_else(|error| panic!("{name}: {error}"))
    }

    pub fn read_json(&self, name: &str) -> Value {
        serde_json::from_str(&self.read(name)).unwrap()
    }

    /// Keeps the environment of the machine running the tests out.
    pub fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_s1post"));
        command
            .args(args)
            .current_dir(self.dir.path())
            .env_clear()
            .env("HOME", self.dir.path())
            .stdin(Stdio::null());
        command
    }

    pub fn s1post(&self, args: &[&str]) -> Ran {
        self.command(args).output().unwrap().into()
    }

    pub fn s1post_reading(&self, args: &[&str], stdin: &[u8]) -> Ran {
        feed(self.command(args), stdin)
    }
}

pub fn feed(mut command: Command, stdin: &[u8]) -> Ran {
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().unwrap();
    // The command may refuse right away without reading anything.
    let _ = child.stdin.take().unwrap().write_all(stdin);
    child.wait_with_output().unwrap().into()
}

/// A GET request with a test script.
pub fn get(name: &str, path: &str, test: &str) -> Value {
    json!({
        "name": name,
        "request": {"method": "GET", "url": format!("{{{{base}}}}{path}")},
        "event": [{"listen": "test", "script": {"exec": test}}],
    })
}

pub const PASS: &str = "pm.test('được', () => {});";
pub const FAIL: &str = "pm.test('sai', () => pm.expect(1).to.equal(2));";
