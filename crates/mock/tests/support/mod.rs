#![allow(dead_code, reason = "each test file only uses part of this")]

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};

use s1post_core::{Scope, Scopes, Variable};
use s1post_mock::{
    Answer, Ask, CallRecord, Examples, Incoming, Live, Mask, Options, Plan, PortChoice, Reply,
    ReplyBody, Watcher,
};
use s1post_runner::Datasets;
use s1post_store::{
    CollectionDoc, Doc, ExampleDoc, ExampleResponse, Field, MockDoc, Place, RequestDoc, Workspace,
};
use tempfile::TempDir;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};

pub struct Shop {
    pub workspace: Workspace,
    pub collection: String,
    pub mock: String,
    pub scopes: Scopes,
    _dir: TempDir,
}

pub fn example(id: &str, status: u16, body: &str) -> ExampleDoc {
    ExampleDoc {
        id: id.into(),
        name: id.into(),
        response: ExampleResponse {
            status,
            body: body.into(),
            ..ExampleResponse::default()
        },
        ..ExampleDoc::default()
    }
}

pub fn request(method: &str, url: &str, examples: Vec<ExampleDoc>) -> RequestDoc {
    RequestDoc {
        name: format!("{method} {url}"),
        method: method.into(),
        url: url.into(),
        examples,
        ..RequestDoc::default()
    }
}

impl Shop {
    pub fn new(requests: Vec<RequestDoc>) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let mut workspace = Workspace::create(dir.path().join("du-an"), "Dự án").unwrap();
        let collection = workspace
            .add(
                Doc::Collection(CollectionDoc {
                    name: "Cửa hàng".into(),
                    ..CollectionDoc::default()
                }),
                &Place::default(),
            )
            .unwrap();
        let inside = Place {
            parent: Some(collection.clone()),
            index: None,
        };
        for request in requests {
            workspace
                .add(Doc::Request(Box::new(request)), &inside)
                .unwrap();
        }
        let mock = workspace
            .add(
                Doc::Mock(Box::new(MockDoc {
                    name: "Cửa hàng".into(),
                    collection: Some(collection.clone()),
                    ..MockDoc::default()
                })),
                &Place::default(),
            )
            .unwrap();
        Self {
            workspace,
            collection,
            mock,
            scopes: Scopes::default(),
            _dir: dir,
        }
    }

    pub fn variables(mut self, variables: &[(&str, &str)]) -> Self {
        let scope: Scope = variables.iter().map(|(a, b)| (*a, *b)).collect();
        self.scopes.environment = scope;
        self
    }

    pub fn secret(mut self, name: &str, value: &str) -> Self {
        let mut variable = Variable::new(name, value);
        variable.kind = Some("secret".into());
        self.scopes.environment.values.push(variable);
        self
    }

    /// Edits the mock's file.
    pub fn set(&mut self, change: impl FnOnce(&mut MockDoc)) {
        let entry = self.workspace.get(&self.mock).unwrap();
        let mut doc = entry.doc.as_ref().clone();
        let Doc::Mock(mock) = &mut doc else {
            panic!("not a mock");
        };
        change(mock);
        self.workspace.save(&self.mock, doc, None).unwrap();
    }

    pub fn plan(&self) -> Plan {
        Plan::read(&self.workspace, &self.mock, &self.scopes).unwrap()
    }
}

/// Turns `GET /a?b=1` with headers and body into a call.
pub fn call(line: &str, headers: &[(&str, &str)], body: &str) -> Incoming {
    let (method, target) = line.split_once(' ').unwrap();
    let (path, query) = match target.split_once('?') {
        Some((path, query)) => (path, Some(query.to_owned())),
        None => (target, None),
    };
    Incoming {
        method: method.into(),
        path: path.into(),
        query,
        headers: headers
            .iter()
            .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
            .collect(),
        body: body.to_owned().into(),
    }
}

pub async fn reply(shop: &Shop, line: &str, headers: &[(&str, &str)], body: &str) -> Reply {
    let plan = Arc::new(shop.plan());
    let scenario = plan.default_scenario().to_owned();
    let doc = Plan::doc(&shop.workspace, &shop.mock).unwrap();
    let scenario = doc.scenarios.iter().find(|one| one.name == scenario);
    let ask = Ask {
        scenario,
        status: None,
    };
    Examples(plan)
        .answer(&call(line, headers, body), &ask)
        .await
}

pub fn text_of(reply: &Reply) -> String {
    match &reply.body {
        ReplyBody::Whole(bytes) => String::from_utf8_lossy(bytes).into_owned(),
        other => panic!("{other:?}"),
    }
}

/// Status and body of the answer.
pub async fn got(shop: &Shop, line: &str) -> (u16, String) {
    let reply = reply(shop, line, &[], "").await;
    (reply.status, text_of(&reply))
}

/// The score of the picked example.
pub async fn score(shop: &Shop, line: &str) -> Option<i32> {
    reply(shop, line, &[], "").await.why.score
}

#[derive(Default)]
pub struct Heard(pub Mutex<Vec<CallRecord>>, pub Arc<AtomicUsize>);

impl Watcher for Heard {
    fn record(&self, call: CallRecord) {
        self.0.lock().unwrap().push(call);
    }
}

/// Masks every occurrence of "kín", and counts how many bytes had to be read.
struct Hide(Arc<AtomicUsize>);

impl Mask for Hide {
    fn field(&self, name: &str, value: &str) -> String {
        if name.eq_ignore_ascii_case("authorization") {
            "••••".into()
        } else {
            self.body(value)
        }
    }

    fn url(&self, url: &str) -> String {
        self.body(url)
    }

    fn body(&self, text: &str) -> String {
        self.0.fetch_add(text.len(), Ordering::Relaxed);
        text.replace("kín", "••••")
    }
}

pub async fn start(plan: Plan, choice: PortChoice) -> (Live, Arc<Heard>) {
    start_with(plan, choice, None).await
}

pub async fn start_with(
    plan: Plan,
    choice: PortChoice,
    datasets: Option<Arc<dyn Datasets>>,
) -> (Live, Arc<Heard>) {
    let heard = Arc::new(Heard::default());
    let options = Options {
        run: 7,
        lan: false,
        token: "chia-khoa-thu".into(),
        datasets,
    };
    let live = Live::start(
        plan,
        choice,
        options,
        heard.clone(),
        Arc::new(Hide(heard.1.clone())),
    )
    .await
    .unwrap();
    (live, heard)
}

/// Sends one HTTP/1.1 request and reads until the server closes.
pub async fn send(port: u16, line: &str, headers: &[(&str, &str)], body: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let (method, target) = line.split_once(' ').unwrap();
    let mut head =
        format!("{method} {target} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n");
    for (name, value) in headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str(&format!("Content-Length: {}\r\n\r\n{body}", body.len()));
    stream.write_all(head.as_bytes()).await.unwrap();
    let mut answer = vec![];
    let _ = stream.read_to_end(&mut answer).await;
    String::from_utf8_lossy(&answer).into_owned()
}

pub fn header(name: &str, value: &str) -> Field {
    Field::new(name, value)
}
