//! Small HTTP server for tests: records exactly what the client sent and replies from a preset table.
//!
//! Runs on its own thread with no async runtime, so it can also test the command line process.

mod connection;
pub mod grpc;
mod reply;
pub mod socket;

use std::{
    collections::HashMap,
    net::{SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
};

pub use reply::Reply;
use serde_json::Value;

/// A request the server received, with header names and order untouched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recorded {
    /// Which connection to the server it came on, starting at 0.
    pub connection: usize,
    /// The request line.
    pub line: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Recorded {
    pub fn method(&self) -> &str {
        self.line.split(' ').next().unwrap_or_default()
    }

    pub fn target(&self) -> &str {
        self.line.split(' ').nth(1).unwrap_or_default()
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

#[derive(Default)]
struct State {
    requests: Mutex<Vec<Recorded>>,
    replies: Mutex<HashMap<String, Vec<Reply>>>,
    served: Mutex<HashMap<String, usize>>,
    stopping: AtomicBool,
}

pub struct Server {
    address: SocketAddr,
    state: Arc<State>,
    accepting: Option<JoinHandle<()>>,
}

impl Server {
    /// By default replies with JSON describing the request it received.
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind a port on 127.0.0.1");
        let address = listener.local_addr().expect("read the bound address");
        let state = Arc::new(State::default());
        let shared = state.clone();
        let accepting = thread::spawn(move || {
            for (index, stream) in listener.incoming().enumerate() {
                if shared.stopping.load(Ordering::Relaxed) {
                    return;
                }
                let Ok(stream) = stream else { continue };
                let shared = shared.clone();
                thread::spawn(move || connection::serve(&stream, index, &shared));
            }
        });
        Self {
            address,
            state,
            accepting: Some(accepting),
        }
    }

    /// Reply table as JSON: a path maps to one reply or an array of replies. `__BASE__` anywhere in
    /// the table stands for the address of this server.
    pub fn with_replies(table: &Value) -> Self {
        let server = Self::start();
        let table: Value =
            serde_json::from_str(&table.to_string().replace("__BASE__", &server.url("")))
                .expect("the server address does not break the JSON");
        for (path, spec) in table.as_object().into_iter().flatten() {
            match spec {
                Value::Array(list) => list
                    .iter()
                    .for_each(|spec| server.reply(path, Reply::from_json(spec))),
                spec => server.reply(path, Reply::from_json(spec)),
            }
        }
        server
    }

    pub fn host(&self) -> String {
        self.address.to_string()
    }

    pub fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.address)
    }

    /// Sets the reply for a path. Called several times, replies go out in turn and the last one repeats.
    pub fn reply(&self, path: &str, reply: Reply) {
        lock(&self.state.replies)
            .entry(path.to_owned())
            .or_default()
            .push(reply);
    }

    pub fn requests(&self) -> Vec<Recorded> {
        lock(&self.state.requests).clone()
    }

    /// Targets of the requests in the order received, separated by spaces.
    pub fn trail(&self) -> String {
        self.requests()
            .iter()
            .map(Recorded::target)
            .collect::<Vec<_>>()
            .join(" ")
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.state.stopping.store(true, Ordering::Relaxed);
        // accept() only wakes on a new connection. A machine out of ports cannot connect, so leave the
        // thread behind rather than wait for it, which would hang the whole test run.
        let woken = TcpStream::connect(self.address).is_ok();
        if let Some(accepting) = self.accepting.take().filter(|_| woken) {
            let _ = accepting.join();
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
