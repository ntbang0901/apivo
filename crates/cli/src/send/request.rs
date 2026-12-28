//! Builds a request from what was typed on the command line.

use std::{io::Read, path::Path};

use anyhow::{Context, Result, bail};
use base64::{Engine, engine::general_purpose::STANDARD};
use s1post_core::Auth;
use s1post_model::{
    BodyDef, BodyMode, Collection, Event, FileSource, FormContent, FormPart, Item, Listen, Node,
    Param, RequestDef, Settings, UrlDef,
};

use super::auth::auth;
use crate::{args::SendArgs, load, problem::typed as typed_wrong};

const JSON: &str = "application/json";
const FORM: &str = "application/x-www-form-urlencoded";

/// What the flags say about the request, besides method and URL.
struct Typed {
    headers: Vec<Param>,
    body: Option<BodyDef>,
    auth: Option<Auth>,
    events: Vec<Event>,
}

impl Typed {
    fn read(args: &SendArgs, stdin: impl Read) -> Result<Self> {
        let mut headers = args
            .header
            .iter()
            .map(|text| header(text))
            .collect::<Result<Vec<_>>>()?;
        let body = body(args, stdin, &mut headers)?;
        Ok(Self {
            headers,
            body,
            auth: auth(args)?,
            events: events(args)?,
        })
    }
}

/// A collection run drops the body of a GET, as Postman does. Here the user typed that body on purpose.
fn keep_body(settings: &mut Settings) {
    settings
        .0
        .insert("disableBodyPruning".to_owned(), true.into());
}

/// Applies what was just typed on top of a saved request, for this send only.
pub fn overlay(
    item: &mut Item,
    method: Option<&str>,
    args: &SendArgs,
    stdin: impl Read,
) -> Result<()> {
    let typed = Typed::read(args, stdin)?;
    if let Some(method) = method {
        item.request.method = method.to_ascii_uppercase();
    }
    let headers = &mut item.request.headers;
    let same = |one: &Param, other: &Param| one.key.eq_ignore_ascii_case(&other.key);
    headers.retain(|saved| !typed.headers.iter().any(|new| same(saved, new)));
    // A typed header that the saved authorization would still overwrite makes the flag useless.
    let by_hand = typed
        .headers
        .iter()
        .any(|one| one.key.eq_ignore_ascii_case("authorization"));
    headers.extend(typed.headers);
    if typed.body.is_some() {
        keep_body(&mut item.settings);
        item.request.body = typed.body;
    }
    if typed.auth.is_some() {
        item.request.auth = typed.auth;
    } else if by_hand {
        item.request.auth = Some(Auth::new("noauth"));
    }
    let events = &mut item.events;
    events.retain(|saved| !typed.events.iter().any(|new| new.listen == saved.listen));
    events.extend(typed.events);
    Ok(())
}

/// A collection with a single request, to take the same path as `s1post run`.
pub fn build(args: &SendArgs, stdin: impl Read) -> Result<Collection> {
    let Typed {
        headers,
        body,
        auth,
        events,
    } = Typed::read(args, stdin)?;
    let (method, url) = target(args, body.is_some())?;
    let mut settings = Settings::default();
    if body.is_some() {
        keep_body(&mut settings);
    }
    let item = Item {
        name: name(&method, &url),
        request: RequestDef {
            method,
            url: UrlDef::parse(&url),
            headers,
            body,
            auth,
            ..RequestDef::default()
        },
        events,
        settings,
        ..Item::default()
    };
    Ok(Collection {
        name: "s1post send".to_owned(),
        nodes: vec![Node::Item(Box::new(item))],
        ..Collection::default()
    })
}

fn target(args: &SendArgs, has_body: bool) -> Result<(String, String)> {
    let is_method = |text: &str| text.chars().all(|c| c.is_ascii_alphabetic() || c == '-');
    let (first, url) = match args.target.as_slice() {
        [method, url] => (Some(method.as_str()), url.as_str()),
        [only, ..] => match only.split_once(' ') {
            Some((method, url)) if is_method(method) => (Some(method), url),
            _ => (None, only.as_str()),
        },
        [] => bail!("missing URL"),
    };
    if let Some(other) = first.filter(|text| !is_method(text)) {
        let other = typed_wrong(other);
        bail!("\"{other}\" is not a method. Only one URL can be sent at a time");
    }
    let method = match (first, args.method.as_deref()) {
        (Some(one), Some(other)) => bail!("the method is given twice: {one} and {other}"),
        (Some(method), None) | (None, Some(method)) => method,
        (None, None) if has_body => "POST",
        (None, None) => "GET",
    };
    Ok((method.to_ascii_uppercase(), full_url(url.trim())))
}

/// This name shows in reports and script errors, so drop the query and the login part of the URL.
fn name(method: &str, url: &str) -> String {
    let address = url.split(['?', '#']).next().unwrap_or_default();
    let path = match address.split_once("://") {
        Some((_, rest)) => rest.find('/').map_or("/", |at| &rest[at..]),
        None => address,
    };
    format!("{method} {path}")
}

/// Short form as in HTTPie: ":3000/users" is port 3000 on this machine, ":/users" the default port.
fn full_url(url: &str) -> String {
    match url.strip_prefix(':') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => format!("http://localhost{rest}"),
        Some(rest) => format!("http://localhost:{rest}"),
        None => url.to_owned(),
    }
}

fn header(text: &str) -> Result<Param> {
    match text.split_once(':') {
        Some((name, value)) if !name.trim().is_empty() => Ok(param(name.trim(), value.trim())),
        // Most often only the token was typed, so it is not repeated.
        _ => bail!("a header must be \"Name: value\", with a colon after the name"),
    }
}

/// The first word, with "…" when there is more.
fn first_word(text: &str) -> String {
    match text.split_once(|c: char| c.is_whitespace() || ":;,".contains(c)) {
        Some((word, _)) => format!("{}…", typed_wrong(word)),
        None => typed_wrong(text).to_owned(),
    }
}

fn param(key: &str, value: &str) -> Param {
    Param {
        key: key.to_owned(),
        value: Some(value.to_owned()),
        ..Param::default()
    }
}

/// Text typed after a flag: `@name` is a file, `@@text` is text starting with "@".
enum Word<'a> {
    Text(&'a str),
    File(&'a str),
}

fn typed(text: &str) -> Word<'_> {
    match text.strip_prefix('@') {
        Some(rest) if rest.starts_with('@') => Word::Text(rest),
        Some(path) => Word::File(path),
        None => Word::Text(text),
    }
}

/// The files the user typed after `-d` and `-F`.
pub fn files(args: &SendArgs) -> impl Iterator<Item = &Path> {
    let form = args.form.iter().filter_map(|cell| cell.split_once('='));
    let values = form.map(|(_, value)| value).chain(args.body.as_deref());
    values.filter_map(|value| match typed(value) {
        Word::File(path) => Some(Path::new(path)),
        Word::Text(_) => None,
    })
}

fn body(
    args: &SendArgs,
    mut stdin: impl Read,
    headers: &mut Vec<Param>,
) -> Result<Option<BodyDef>> {
    if !args.form.is_empty() {
        return form(args).map(Some);
    }
    let Some(text) = args.body.as_deref() else {
        return Ok(None);
    };
    let mut body = BodyDef::default();
    let mut content_type = None;
    if text == "-" {
        let mut content = vec![];
        stdin
            .read_to_end(&mut content)
            .context("cannot read stdin")?;
        if let Ok(text) = std::str::from_utf8(&content) {
            content_type = Some(looks_like(text).unwrap_or("text/plain"));
        }
        body.mode = Some(BodyMode::File);
        body.file = Some(FileSource::Content(STANDARD.encode(content)));
    } else {
        match typed(text) {
            Word::File(path) => {
                body.mode = Some(BodyMode::File);
                body.file = Some(FileSource::Path(path.to_owned()));
            }
            Word::Text(text) => {
                body.mode = Some(BodyMode::Raw);
                body.raw = Some(text.to_owned());
                match looks_like(text) {
                    Some(JSON) => body.language = Some("json".to_owned()),
                    other => content_type = other,
                }
            }
        }
    }
    let is_typed = headers
        .iter()
        .any(|header| header.key.eq_ignore_ascii_case("Content-Type"));
    if let Some(kind) = content_type.filter(|_| !is_typed) {
        headers.push(param("Content-Type", kind));
    }
    Ok(Some(body))
}

/// Content type guessed from the text, only for the two forms typed most.
fn looks_like(text: &str) -> Option<&'static str> {
    let text = text.trim();
    if text.starts_with(['{', '[']) && !text.starts_with("{{") {
        return Some(JSON);
    }
    let is_form = text.find('=').is_some_and(|at| at > 0) && !text.contains(char::is_whitespace);
    is_form.then_some(FORM)
}

fn form(args: &SendArgs) -> Result<BodyDef> {
    let mut body = BodyDef {
        mode: Some(if args.urlencoded {
            BodyMode::UrlEncoded
        } else {
            BodyMode::FormData
        }),
        ..BodyDef::default()
    };
    for cell in &args.form {
        let Some((name, value)) = cell.split_once('=').filter(|(name, _)| !name.is_empty()) else {
            bail!(
                "a form field must be \"name=value\" or \"name=@file\", not \"{}\"",
                first_word(cell)
            );
        };
        let content = match typed(value) {
            Word::Text(text) if args.urlencoded => {
                body.urlencoded.push(param(name, text));
                continue;
            }
            Word::File(_) if args.urlencoded => bail!(
                "--urlencoded cannot send files (field \"{name}\"). To send the text \"{value}\" type \"@{value}\""
            ),
            Word::Text(text) => FormContent::Text(text.to_owned()),
            Word::File(path) => FormContent::Files(vec![path.to_owned()]),
        };
        body.formdata.push(FormPart {
            key: name.to_owned(),
            content,
            content_type: None,
            file_name: None,
            disabled: false,
            extra: Default::default(),
        });
    }
    Ok(body)
}

fn events(args: &SendArgs) -> Result<Vec<Event>> {
    let files = [
        (Listen::PreRequest, &args.script_before),
        (Listen::Test, &args.script_after),
    ];
    let files = files
        .into_iter()
        .filter_map(|(listen, path)| Some((listen, path.as_ref()?)));
    files
        .map(|(listen, path)| {
            Ok(Event {
                listen,
                source: load::text(path)?,
                disabled: false,
                extra: Default::default(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use clap::Parser;
    use s1post_model::{Item, Node};
    use serde_json::{Value, json};

    use super::*;
    use crate::args::{Cli, Command};

    fn item(typed: &[&str], stdin: &str) -> Result<Item> {
        let cli = Cli::try_parse_from([&["s1post", "send"], typed].concat())?;
        let Command::Send(args) = cli.command else {
            unreachable!()
        };
        let mut collection = build(&args, stdin.as_bytes())?;
        assert_eq!(collection.nodes.len(), 1);
        match collection.nodes.remove(0) {
            Node::Item(item) => Ok(*item),
            Node::Folder(_) => unreachable!(),
        }
    }

    /// The request as v2.1 JSON, the form every Postman user can read.
    fn request(typed: &[&str]) -> Value {
        item(typed, "").unwrap().request.to_value()
    }

    fn refusal(typed: &[&str]) -> String {
        crate::problem::explain(&item(typed, "").unwrap_err())
    }

    #[test]
    fn method_and_url() {
        for (typed, method, url) in [
            (&["http://a.vn/b?c=1"][..], "GET", "http://a.vn/b?c=1"),
            (&["put", "a.vn"], "PUT", "a.vn"),
            (&["DELETE http://a.vn/x"], "DELETE", "http://a.vn/x"),
            (&["-X", "patch", "http://a.vn"], "PATCH", "http://a.vn"),
            (&[":3000/users"], "GET", "http://localhost:3000/users"),
            (&[":3000"], "GET", "http://localhost:3000"),
            (&[":/users"], "GET", "http://localhost/users"),
            (&["{{base url}}/x"], "GET", "{{base url}}/x"),
            (&["http://a.vn", "-d", "x"], "POST", "http://a.vn"),
            (&["http://a.vn", "-F", "a=1"], "POST", "http://a.vn"),
            (&["GET", "http://a.vn", "-d", "x"], "GET", "http://a.vn"),
        ] {
            let request = request(typed);
            let shown = (request["method"].as_str(), request["url"]["raw"].as_str());
            assert_eq!(shown, (Some(method), Some(url)), "{typed:?}");
        }
        for (url, name) in [
            ("http://an:pw@a.vn/b?token=c", "GET /b"),
            ("a.vn?token=c#d", "GET a.vn"),
            ("{{base}}/x", "GET {{base}}/x"),
            ("http://a.vn", "GET /"),
        ] {
            assert_eq!(item(&[url], "").unwrap().name, name);
        }
        assert_eq!(
            refusal(&["POST", "http://a.vn", "-X", "PUT"]),
            "the method is given twice: POST and PUT"
        );
        assert_eq!(
            refusal(&["http://a.vn", "http://b.vn"]),
            "\"http://a.vn\" is not a method. Only one URL can be sent at a time"
        );
    }

    #[test]
    fn a_body_typed_for_get_is_really_sent() {
        let item = item(&["GET", "http://a.vn", "-d", "{}"], "").unwrap();
        assert_eq!(item.settings.0["disableBodyPruning"], true);
    }

    #[test]
    fn headers_are_split_at_the_first_colon() {
        let request = request(&[
            "a.vn",
            "-H",
            "X-A: b: c",
            "-H",
            "X-Trống:",
            "-H",
            "x-a:{{d}}",
        ]);
        assert_eq!(
            request["header"],
            json!([
                {"key": "X-A", "value": "b: c"},
                {"key": "X-Trống", "value": ""},
                {"key": "x-a", "value": "{{d}}"}
            ])
        );
        assert_eq!(
            refusal(&["a.vn", "-H", "Zx1Cv2Bn3Mq4 b"]),
            "a header must be \"Name: value\", with a colon after the name"
        );
    }

    #[test]
    fn a_typed_body_gets_the_type_it_looks_like() {
        let json = json!({"mode": "raw", "raw": " {\"a\": {{b}}}", "options": {"raw": {"language": "json"}}});
        assert_eq!(request(&["a.vn", "-d", " {\"a\": {{b}}}"])["body"], json);
        assert_eq!(
            request(&["a.vn", "-d", "[]"])["body"]["options"]["raw"]["language"],
            "json"
        );

        let form = request(&["a.vn", "-d", "a=1&b=x%20y&c"]);
        assert_eq!(form["body"], json!({"mode": "raw", "raw": "a=1&b=x%20y&c"}));
        assert_eq!(
            form["header"],
            json!([{"key": "Content-Type", "value": "application/x-www-form-urlencoded"}])
        );

        for text in ["xin chào", "a = 1", "x", "https://a.vn/?a=1 là gì"] {
            let request = request(&["a.vn", "-d", text]);
            assert_eq!(request["body"], json!({"mode": "raw", "raw": text}));
            assert_eq!(request["header"], json!([]), "{text}");
        }

        let typed = request(&["a.vn", "-d", "a=1", "-H", "content-type: text/x"]);
        assert_eq!(
            typed["header"],
            json!([{"key": "content-type", "value": "text/x"}])
        );
    }

    #[test]
    fn a_body_can_come_from_a_file_or_stdin_untouched() {
        let file = request(&["a.vn", "-d", "@ảnh.png"]);
        assert_eq!(
            file["body"],
            json!({"mode": "file", "file": {"src": "ảnh.png"}})
        );
        let at_sign = request(&["a.vn", "-d", "@@an"]);
        assert_eq!(at_sign["body"]["raw"], "@an");

        let typed = |typed: &[&str], stdin| item(typed, stdin).unwrap().request.to_value();
        let piped = typed(&["a.vn", "-d", "-"], "{\"a\": \"{{b}}\"}\n");
        assert_eq!(
            piped["body"],
            json!({"mode": "file", "file": {"content": "eyJhIjogInt7Yn19In0K"}})
        );
        assert_eq!(
            piped["header"],
            json!([{"key": "Content-Type", "value": "application/json"}])
        );
        let words = typed(&["a.vn", "-d", "-"], "chữ");
        assert_eq!(
            words["header"],
            json!([{"key": "Content-Type", "value": "text/plain"}])
        );
    }

    #[test]
    fn form_cells_hold_text_or_files() {
        let cells = [
            "-F", "a=1=2", "-F", "f=@x.png", "-F", "t=@@an", "-F", "rỗng=",
        ];
        assert_eq!(
            request(&[&["a.vn"], &cells[..]].concat())["body"],
            json!({"mode": "formdata", "formdata": [
                {"key": "a", "value": "1=2", "type": "text"},
                {"key": "f", "src": "x.png", "type": "file"},
                {"key": "t", "value": "@an", "type": "text"},
                {"key": "rỗng", "value": "", "type": "text"}
            ]})
        );
        assert_eq!(
            request(&["a.vn", "--urlencoded", "-F", "a=1", "-F", "t=@@an"])["body"],
            json!({"mode": "urlencoded", "urlencoded": [
                {"key": "a", "value": "1"}, {"key": "t", "value": "@an"}
            ]})
        );
        assert_eq!(
            refusal(&["a.vn", "--urlencoded", "-F", "f=@x.png"]),
            "--urlencoded cannot send files (field \"f\"). To send the text \"@x.png\" type \"@@x.png\""
        );
        assert_eq!(
            refusal(&["a.vn", "-F", "abc"]),
            "a form field must be \"name=value\" or \"name=@file\", not \"abc\""
        );
        assert!(refusal(&["a.vn", "-F", "Zx1Cv2Bn3Mq4"]).ends_with("\"****\""));
    }

    #[test]
    fn logging_in() {
        for (typed, auth) in [
            (
                &["-u", "an:mật:khẩu"][..],
                json!({"type": "basic", "basic": [
                    {"key": "username", "value": "an", "type": "string"},
                    {"key": "password", "value": "mật:khẩu", "type": "string"}
                ]}),
            ),
            (
                &["-u", "an"],
                json!({"type": "basic", "basic": [
                    {"key": "username", "value": "an", "type": "string"},
                    {"key": "password", "value": "", "type": "string"}
                ]}),
            ),
            (
                &["--bearer", "{{t}}"],
                json!({"type": "bearer", "bearer": [{"key": "token", "value": "{{t}}", "type": "string"}]}),
            ),
            (
                &[
                    "--auth",
                    "awsv4",
                    "--auth-param",
                    "accessKey=AK",
                    "--auth-param",
                    "region=a=b",
                ],
                json!({"type": "awsv4", "awsv4": [
                    {"key": "accessKey", "value": "AK", "type": "string"},
                    {"key": "region", "value": "a=b", "type": "string"}
                ]}),
            ),
        ] {
            let mut shown = request(&[&["a.vn"], typed].concat())["auth"].take();
            let kind = shown["type"].as_str().unwrap().to_owned();
            let by_name = |pair: &Value| pair["key"].as_str().unwrap().to_owned();
            let mut expected = auth;
            for auth in [&mut shown, &mut expected] {
                auth[&kind].as_array_mut().unwrap().sort_by_key(by_name);
            }
            assert_eq!(shown, expected, "{typed:?}");
        }
        assert_eq!(
            refusal(&["a.vn", "--auth", "aws"]),
            "unknown authorization type \"aws\". Available: basic, bearer, apikey, oauth2, digest, ntlm, awsv4, hawk, oauth1, jwt, asap, edgegrid"
        );
        assert_eq!(
            refusal(&["a.vn", "--auth", "ntlm", "--auth-param", "user=an"]),
            "ntlm has no parameter \"user\". Available: username, password, domain, workstation"
        );
    }

    #[test]
    fn a_key_typed_in_the_wrong_place_is_not_repeated() {
        let said = refusal(&["a.vn", "--auth", "basic", "--auth-param", "Zx1Cv2Bn3Mq4="]);
        assert!(said.contains("parameter \"****\""), "{said}");
    }

    #[test]
    fn scripts_come_from_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.js");
        std::fs::write(&path, "pm.test('a', () => {});").unwrap();
        let path = path.to_str().unwrap();
        let item = item(
            &["a.vn", "--script-before", path, "--script-after", path],
            "",
        )
        .unwrap();
        let events: Vec<_> = item
            .events
            .iter()
            .map(|event| (event.listen.clone(), event.source.as_str()))
            .collect();
        let source = "pm.test('a', () => {});";
        assert_eq!(
            events,
            [
                (s1post_model::Listen::PreRequest, source),
                (s1post_model::Listen::Test, source)
            ]
        );
        let missing = refusal(&["a.vn", "--script-after", "không.js"]);
        assert_eq!(missing, "cannot read không.js: no such file");
    }
}
