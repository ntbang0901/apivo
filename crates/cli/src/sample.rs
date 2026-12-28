//! A fake run with every kind of result, for the report tests.

use std::{
    io::{self, Write},
    sync::{Arc, Mutex},
    time::{Duration, SystemTime},
};

use s1post_core::{
    Body, Connection, Exchange, Headers, Hop, HttpVersion, Request, Response, Scope, Scopes,
    SentRequest, Timings, Variable, WireUrl,
};
use s1post_http::{HttpError, SendError};
use s1post_model::{Collection, Encoding, RequestDef, UrlDef};
use s1post_runner::{
    Event, ItemInfo, ItemOutcome, ItemReport, Listener, LoginSecrets, RunEnd, ScriptCount,
    ScriptFailure, Source, TestReport,
};
use s1post_script::{LogLevel, Phase, ScriptError, TestResult, TestStatus};
use serde_json::{Value, json};

use crate::{
    ledger::{ItemRecord, Ledger, Results},
    report::RunRecord,
};

/// 2025-01-02T03:04:05Z
pub const START: u64 = 1_735_787_045;
pub const SECRET: &str = "bí-mật-123";

pub fn info(id: &str, parents: &[&str], name: &str) -> Arc<ItemInfo> {
    let parents = [&["Shop"], parents].concat();
    Arc::new(ItemInfo {
        id: id.to_owned(),
        name: name.to_owned(),
        parents: parents.into_iter().map(str::to_owned).collect(),
        index: id[1..].parse::<usize>().map_or(0, |number| number - 1),
    })
}

pub fn at(seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(START + seconds)
}

fn url(text: &str) -> WireUrl {
    UrlDef::parse(text).to_wire(Encoding::Standard).unwrap()
}

fn timings(seconds: u64, millis: u64) -> Timings {
    let ms = Duration::from_millis;
    Timings {
        started_at: at(seconds),
        dns: Some(ms(1)),
        tcp: Some(ms(2)),
        tls: None,
        send: ms(1),
        wait: ms(millis - 5),
        download: ms(1),
        total: ms(millis),
    }
}

pub fn hop(line: &str, sent: &str, status: u16, body: &str, seconds: u64, millis: u64) -> Hop {
    let (method, address) = line.split_once(' ').unwrap();
    let mut headers = Headers::from_iter([("Host", "shop.test")]);
    if !sent.is_empty() {
        headers.push("Content-Type", "application/json");
        headers.push("Authorization", format!("Bearer {SECRET}"));
    }
    let kind = if body.starts_with('{') {
        "application/json"
    } else {
        "text/plain"
    };
    Hop {
        request: SentRequest {
            method: method.to_owned(),
            url: url(address),
            version: HttpVersion::Http11,
            headers,
            body: Body::from(sent.to_owned()),
            header_bytes: 80,
            body_bytes: sent.len() as u64,
        },
        response: Some(Response {
            status,
            reason: s1post_runner::reason_phrase(status).to_owned(),
            version: HttpVersion::Http11,
            headers: Headers::from_iter([("Content-Type", kind), ("Set-Cookie", "sid=1; Path=/")]),
            trailers: Headers::new(),
            body: body.to_owned().into(),
            header_bytes: 60,
            body_bytes: body.len() as u64,
            decode_error: None,
        }),
        timings: timings(seconds, millis),
        connection: Some(Connection {
            mock: None,
            local: None,
            remote: Some("127.0.0.1:80".parse().unwrap()),
            reused: false,
            proxy: None,
            tls: None,
        }),
        refused_cookies: vec![],
        warnings: vec![],
    }
}

pub fn exchange(hops: Vec<Hop>) -> Arc<Exchange> {
    Arc::new(Exchange::new(hops).unwrap())
}

pub fn error(name: &str, message: &str) -> ScriptError {
    ScriptError {
        name: name.to_owned(),
        message: message.to_owned(),
        stack: Some(format!("{name}: {message}\n    at Orders/test:3:5")),
    }
}

pub fn test(index: u32, name: &str, status: TestStatus) -> TestResult {
    TestResult {
        name: name.to_owned(),
        index,
        status,
    }
}

pub fn scopes() -> Arc<Scopes> {
    let token = Variable {
        kind: Some("secret".to_owned()),
        ..Variable::new("token", SECRET)
    };
    Arc::new(Scopes {
        environment: Scope {
            name: Some("dev".to_owned()),
            values: vec![token],
            ..Scope::default()
        },
        ..Scopes::default()
    })
}

pub fn report(
    info: &Arc<ItemInfo>,
    seconds: u64,
    request: Value,
    outcome: ItemOutcome,
) -> ItemReport {
    ItemReport {
        item: info.clone(),
        position: seconds as usize,
        iteration: 0,
        attempt: 1,
        started_at: at(seconds),
        elapsed: Duration::from_millis(30),
        request,
        outcome,
        tests: vec![],
        scripts: ScriptCount {
            before_request: 1,
            test: 1,
        },
        script_errors: vec![],
        script_requests: 0,
        send_failures: vec![],
        visualizer: None,
        warnings: vec![],
    }
}

fn owned(item: &Arc<ItemInfo>, result: &TestResult) -> TestReport {
    TestReport {
        phase: Phase::Test,
        owner: item.name.clone(),
        result: result.clone(),
    }
}

/// Four requests: one passing, one with a failed test, one that cannot connect, one skipped by a script.
pub fn events() -> Vec<Event> {
    let login = info("i1", &[], "Sign in");
    let show = info("i2", &["Orders"], "Get order");
    let delete = info("i3", &["Orders"], "Delete order");
    let clean = info("i4", &[], "Cleanup");
    let start = |item: &Arc<ItemInfo>| Event::ItemStarted {
        item: item.clone(),
        iteration: 0,
        attempt: 1,
    };
    let traffic = |item: &Arc<ItemInfo>, source, result| Event::Traffic {
        item: item.clone(),
        source,
        result,
    };
    let tested = |item: &Arc<ItemInfo>, result: &TestResult| Event::Test {
        item: item.clone(),
        phase: Phase::Test,
        result: result.clone(),
    };

    let token = exchange(vec![hop(
        "POST http://shop.test/login",
        &format!("{{\"key\":\"{SECRET}\"}}"),
        200,
        &format!("{{\"token\":\"{SECRET}\",\"n\":1.0}}"),
        0,
        22,
    )]);
    let passed = test(0, "has a token", TestStatus::Passed);

    let moved = exchange(vec![
        hop("GET http://shop.test/a?x=1", "", 302, "", 1, 10),
        hop("GET http://shop.test/b", "", 404, "<not found>", 1, 12),
    ]);
    let extra = exchange(vec![hop("GET http://shop.test/log", "", 200, "ok", 1, 7)]);
    let assertion = error("AssertionError", "expected 404 to equal 200");
    let failed = test(0, "returns <200>", TestStatus::Failed(assertion));
    let skipped = test(1, "has an order", TestStatus::Skipped);

    let refused = Arc::new(SendError {
        error: HttpError::Closed,
        hops: vec![Hop {
            response: None,
            ..hop("DELETE http://shop.test/a", "", 200, "", 2, 5)
        }],
    });

    let answered = |exchange: &Arc<Exchange>| ItemOutcome::Answered(exchange.clone());
    let request =
        |method: &str, url: &str| json!({"method": method, "url": {"raw": url}, "header": []});
    let first = ItemReport {
        tests: vec![owned(&login, &passed)],
        warnings: vec!["undeclared variables: page".to_owned()],
        ..report(
            &login,
            0,
            request("POST", "http://shop.test/login"),
            answered(&token),
        )
    };
    let second = ItemReport {
        tests: vec![owned(&show, &failed), owned(&show, &skipped)],
        script_errors: vec![ScriptFailure {
            phase: Phase::Test,
            owner: "Orders".to_owned(),
            error: error("TypeError", "x is not a function"),
        }],
        script_requests: 1,
        ..report(
            &show,
            1,
            request("GET", "http://shop.test/a?x=1"),
            answered(&moved),
        )
    };
    let third = report(
        &delete,
        2,
        request("DELETE", "http://shop.test/a"),
        ItemOutcome::Failed(refused.clone()),
    );
    let fourth = report(
        &clean,
        3,
        request("GET", "http://shop.test/"),
        ItemOutcome::Skipped,
    );

    vec![
        Event::RunStarted {
            collection: "Shop".to_owned(),
            iterations: 1,
            requests: 4,
        },
        Event::IterationStarted { iteration: 0 },
        start(&login),
        Event::Warning {
            item: Some(login.clone()),
            text: "undeclared variables: page".to_owned(),
        },
        Event::Console {
            item: login.clone(),
            level: LogLevel::Log,
            values: vec![json!("token is"), json!({"t": SECRET}), json!(1)],
        },
        traffic(&login, Source::Request, Ok(token)),
        tested(&login, &passed),
        Event::ItemFinished(Arc::new(first)),
        start(&show),
        traffic(&show, Source::Request, Ok(moved)),
        traffic(&show, Source::Script, Ok(extra)),
        tested(&show, &failed),
        tested(&show, &skipped),
        Event::ItemFinished(Arc::new(second)),
        start(&delete),
        traffic(&delete, Source::Request, Err(refused)),
        Event::ItemFinished(Arc::new(third)),
        start(&clean),
        Event::ItemFinished(Arc::new(fourth)),
        Event::IterationFinished { iteration: 0 },
    ]
}

pub fn records() -> Vec<ItemRecord> {
    results().items
}

pub fn results() -> Results {
    let ledger = Ledger::new(true);
    events().iter().for_each(|event| ledger.on(event));
    ledger.take()
}

pub fn run_record() -> RunRecord {
    let request =
        |id: &str, name: &str| json!({"id": id, "name": name, "request": "http://shop.test/a"});
    let collection = json!({
        "info": {"_postman_id": "c1", "name": "Shop"},
        "item": [
            request("i1", "Sign in"),
            {"id": "f1", "name": "Orders", "item": [request("i2", "Get order"), request("i3", "Delete order")]},
            request("i4", "Cleanup"),
        ]
    });
    RunRecord {
        collection: Collection::from_value(&collection).unwrap(),
        scopes: Scopes::clone(&scopes()),
        started_at: at(0),
        elapsed: Duration::from_millis(150),
        iterations: 1,
        requests: 4,
        end: Some(RunEnd::Completed),
        results: results(),
    }
}

/// A request as it would be sent, for preview mode.
pub fn preview() -> ItemOutcome {
    let request = Request {
        method: "POST".to_owned(),
        url: url("http://shop.test/a?x=1"),
        headers: Headers::from_iter([("Content-Type", "application/json")]),
        body: Body::from(r#"{"a":1}"#),
    };
    ItemOutcome::Preview {
        proxy: None,
        request: request.into(),
        unsigned: RequestDef::default().into(),
        login: LoginSecrets::default(),
    }
}

/// A sink that tests can read back.
#[derive(Clone, Default)]
pub struct Shared(Arc<Mutex<Vec<u8>>>);

impl Shared {
    pub fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }
}

impl Write for Shared {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
