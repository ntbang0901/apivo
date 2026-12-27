//! Server HTTP nhỏ để test: giữ lại đúng những gì client đã gửi, trả lời theo bảng định sẵn.
//!
//! Chạy trên luồng riêng, không cần runtime async, nên test được cả tiến trình dòng lệnh.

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

/// Một request server đã nhận, tên và thứ tự header giữ nguyên.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recorded {
    /// Kết nối thứ mấy tới server, bắt đầu từ 0.
    pub connection: usize,
    /// Dòng đầu của request.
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
    /// Mặc định trả về JSON kể lại request vừa nhận.
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("mở cổng trên 127.0.0.1");
        let address = listener.local_addr().expect("đọc cổng vừa mở");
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

    /// Bảng trả lời dạng JSON: đường dẫn sang một câu trả lời hoặc mảng câu trả lời. Chữ `__BASE__` ở bất kỳ đâu
    /// trong bảng là địa chỉ của chính server này.
    pub fn with_replies(table: &Value) -> Self {
        let server = Self::start();
        let table: Value =
            serde_json::from_str(&table.to_string().replace("__BASE__", &server.url("")))
                .expect("địa chỉ server không làm hỏng JSON");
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

    /// Đặt câu trả lời cho một đường dẫn. Gọi nhiều lần thì trả lần lượt, cái cuối lặp lại mãi.
    pub fn reply(&self, path: &str, reply: Reply) {
        lock(&self.state.replies)
            .entry(path.to_owned())
            .or_default()
            .push(reply);
    }

    pub fn requests(&self) -> Vec<Recorded> {
        lock(&self.state.requests).clone()
    }

    /// Đường dẫn của các request theo thứ tự nhận, cách nhau bằng dấu cách.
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
        // accept() chỉ thức dậy khi có kết nối mới. Máy hết cổng thì không nối được, lúc đó bỏ luồng kia
        // lại chứ không chờ, vì chờ là treo cả bộ test.
        let woken = TcpStream::connect(self.address).is_ok();
        if let Some(accepting) = self.accepting.take().filter(|_| woken) {
            let _ = accepting.join();
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
