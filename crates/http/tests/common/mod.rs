//! A raw server and a few request builders shared by the tests.
#![allow(dead_code)]

pub mod pki;
pub mod proxies;

use std::{
    future::Future,
    net::SocketAddr,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use s1post_core::{Body, Exchange, Headers, Request, WireUrl};
use s1post_http::{Client, ClientConfig, HttpError, SendError, SendOptions};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    task::JoinSet,
};

pub trait Io: AsyncRead + AsyncWrite + Send + Unpin {}
impl<T: AsyncRead + AsyncWrite + Send + Unpin> Io for T {}

/// A request exactly as the server received it, untouched.
#[derive(Clone, Debug, Default)]
pub struct Received {
    pub head: Vec<u8>,
    pub body: Vec<u8>,
}

impl Received {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.head).into_owned()
    }

    pub fn line(&self) -> String {
        self.text().lines().next().unwrap_or_default().to_owned()
    }

    pub fn headers(&self) -> Vec<(String, String)> {
        self.text()
            .lines()
            .skip(1)
            .filter_map(|line| line.split_once(':'))
            .map(|(name, value)| (name.to_owned(), value.trim().to_owned()))
            .collect()
    }

    pub fn header(&self, name: &str) -> Option<String> {
        let found = self
            .headers()
            .into_iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name));
        found.map(|(_, value)| value)
    }
}

pub struct Conn {
    pub io: Box<dyn Io>,
    pub buf: Vec<u8>,
    pub index: usize,
    /// The address of this server.
    pub addr: SocketAddr,
    log: Arc<Mutex<Vec<Received>>>,
}

impl Conn {
    /// Reads more. Returns false once the other side has closed.
    pub async fn more(&mut self) -> bool {
        let mut chunk = [0; 16 * 1024];
        match self.io.read(&mut chunk).await {
            Ok(n) if n > 0 => {
                self.buf.extend_from_slice(&chunk[..n]);
                true
            }
            _ => false,
        }
    }

    pub async fn head(&mut self) -> Option<Received> {
        loop {
            if let Some(end) = find(&self.buf, b"\r\n\r\n") {
                let head = self.buf.drain(..end + 4).collect();
                let received = Received { head, body: vec![] };
                self.log.lock().unwrap().push(received.clone());
                return Some(received);
            }
            if !self.more().await {
                return None;
            }
        }
    }

    pub async fn take(&mut self, len: usize) -> Option<Vec<u8>> {
        while self.buf.len() < len {
            if !self.more().await {
                return None;
            }
        }
        Some(self.buf.drain(..len).collect())
    }

    /// Reads one whole request. A chunked body keeps its framing.
    pub async fn request(&mut self) -> Option<Received> {
        let mut received = self.head().await?;
        let chunked = received
            .header("transfer-encoding")
            .is_some_and(|v| v.contains("chunked"));
        if chunked {
            while !self.buf.ends_with(b"0\r\n\r\n") {
                if !self.more().await {
                    return None;
                }
            }
            received.body = std::mem::take(&mut self.buf);
        } else if let Some(len) = received.header("content-length") {
            received.body = self.take(len.parse().unwrap()).await?;
        }
        *self.log.lock().unwrap().last_mut().unwrap() = received.clone();
        Some(received)
    }

    pub async fn send(&mut self, data: impl AsRef<[u8]>) {
        let _ = self.io.write_all(data.as_ref()).await;
        let _ = self.io.flush().await;
    }

    /// Waits until the client closes the connection.
    pub async fn closed(&mut self) {
        while self.more().await {}
    }
}

pub fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

pub struct Server {
    pub addr: SocketAddr,
    accepted: Arc<AtomicUsize>,
    log: Arc<Mutex<Vec<Received>>>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Server {
    pub fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.addr)
    }

    pub fn https(&self, host: &str, path: &str) -> String {
        format!("https://{host}:{}{path}", self.addr.port())
    }

    pub fn accepted(&self) -> usize {
        self.accepted.load(Ordering::SeqCst)
    }

    pub fn requests(&self) -> Vec<Received> {
        self.log.lock().unwrap().clone()
    }
}

/// Runs this function once per connection. The connection closes when the function ends.
pub async fn server<F, Fut>(handler: F) -> Server
where
    F: Fn(Conn) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    server_on("127.0.0.1:0", handler).await
}

pub async fn server_on<F, Fut>(address: &str, handler: F) -> Server
where
    F: Fn(Conn) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    wrapped(
        address,
        |io| async { Some(Box::new(io) as Box<dyn Io>) },
        handler,
    )
    .await
}

/// Like server(), but allows wrapping the connection in another layer (TLS).
pub async fn wrapped<W, WFut, F, Fut>(address: &str, wrap: W, handler: F) -> Server
where
    W: Fn(TcpStream) -> WFut + Send + Sync + 'static,
    WFut: Future<Output = Option<Box<dyn Io>>> + Send + 'static,
    F: Fn(Conn) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    let listener = TcpListener::bind(address).await.unwrap();
    let addr = listener.local_addr().unwrap();
    let accepted = Arc::new(AtomicUsize::new(0));
    let log = Arc::new(Mutex::new(vec![]));
    let (count, requests) = (accepted.clone(), log.clone());
    let task = tokio::spawn(async move {
        let handler = Arc::new(handler);
        let mut running = JoinSet::new();
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            let index = count.fetch_add(1, Ordering::SeqCst);
            let (stream, handler, log) = (wrap(stream), handler.clone(), requests.clone());
            running.spawn(async move {
                if let Some(io) = stream.await {
                    handler(Conn {
                        io,
                        buf: vec![],
                        index,
                        addr,
                        log,
                    })
                    .await;
                }
            });
        }
    });
    Server {
        addr,
        accepted,
        log,
        task,
    }
}

/// Answers every request with exactly these bytes, keeping the connection open.
pub async fn always(reply: impl AsRef<[u8]>) -> Server {
    let reply = reply.as_ref().to_vec();
    server(move |mut conn| {
        let reply = reply.clone();
        async move {
            while conn.request().await.is_some() {
                conn.send(&reply).await;
            }
        }
    })
    .await
}

/// Answers one request and closes the connection.
pub async fn once(reply: impl AsRef<[u8]>) -> Server {
    let reply = reply.as_ref().to_vec();
    server(move |mut conn| {
        let reply = reply.clone();
        async move {
            conn.request().await;
            conn.send(&reply).await;
        }
    })
    .await
}

pub const OK: &str = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok";

pub fn url(text: &str) -> WireUrl {
    let (scheme, rest) = text.split_once("://").unwrap();
    let (rest, fragment) = match rest.split_once('#') {
        Some((rest, fragment)) => (rest, Some(fragment.to_owned())),
        None => (rest, None),
    };
    let (rest, query) = match rest.split_once('?') {
        Some((rest, query)) => (rest, Some(query.to_owned())),
        None => (rest, None),
    };
    let slash = rest.find('/').unwrap_or(rest.len());
    let (authority, path) = rest.split_at(slash);
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) if !port.ends_with(']') => (host, port.parse().ok()),
        _ => (authority, None),
    };
    WireUrl {
        scheme: scheme.into(),
        username: None,
        password: None,
        host: host.trim_matches(['[', ']']).into(),
        port,
        path: if path.is_empty() { "/" } else { path }.into(),
        query,
        fragment,
    }
}

pub fn request(method: &str, target: &str) -> Request {
    Request {
        method: method.into(),
        url: url(target),
        headers: Headers::new(),
        body: Body::empty(),
    }
}

pub fn get(target: &str) -> Request {
    request("GET", target)
}

pub fn post(target: &str, body: impl Into<bytes::Bytes>) -> Request {
    let mut request = request("POST", target);
    request.body = Body::from(body);
    request
}

pub fn client() -> Client {
    Client::new(ClientConfig::default()).unwrap()
}

pub fn options() -> SendOptions {
    SendOptions::default()
}

/// Sends, and fails the test if it hangs, so the error shows instead of standing still.
pub async fn send_with(
    client: &Client,
    request: Request,
    options: &SendOptions,
) -> Result<Exchange, Box<SendError>> {
    tokio::time::timeout(Duration::from_secs(20), client.send(request, options))
        .await
        .expect("send hung")
}

pub async fn send(client: &Client, request: Request) -> Exchange {
    send_with(client, request, &options()).await.unwrap()
}

pub async fn fail(client: &Client, request: Request, options: &SendOptions) -> HttpError {
    send_with(client, request, options).await.unwrap_err().error
}

/// Repeatable random numbers, so a failing test fails again.
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    pub fn below(&mut self, limit: usize) -> usize {
        (self.next() % limit as u64) as usize
    }
}

pub fn temp_path(name: &str) -> std::path::PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let unique = NEXT.fetch_add(1, Ordering::SeqCst);
    std::env::temp_dir().join(format!(
        "s1post-http-{}-{unique}-{name}",
        std::process::id()
    ))
}
