//! A real gRPC server for tests: the methods of `grpc/api/shop.proto`, reflection and TLS. Speaks
//! HTTP/2 with the `h2` crate on its own thread, so any test can use it.
//!
//! Request metadata controls the reply: `x-gzip` compresses messages, `x-split` sends one byte at a
//! time, `x-pause-ms` waits between the messages of `Spread`.

mod fixtures;
mod orders;
mod reflection;
mod tls;

use std::{
    net::{SocketAddr, TcpListener},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
};

use bytes::Bytes;
use s1post_grpc::{Schema, Sources};
use tokio::{net::TcpStream, sync::oneshot};

pub use fixtures::e2e_fixtures;
pub use tls::GrpcCertificates;

/// The server's definition files, with paths relative as in a workspace.
pub const SHOP_FILES: [(&str, &str); 3] = [
    ("api/shop.proto", include_str!("../../grpc/api/shop.proto")),
    (
        "api/shared/money.proto",
        include_str!("../../grpc/api/shared/money.proto"),
    ),
    (
        "vendor/common/page.proto",
        include_str!("../../grpc/vendor/common/page.proto"),
    ),
];

struct Shop;

impl Sources for Shop {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        let found = SHOP_FILES.iter().find(|(name, _)| *name == path);
        found.map(|(_, text)| text.as_bytes().to_vec())
    }
}

pub fn shop_schema() -> Schema {
    let files = ["api/shop.proto".to_owned()];
    let paths = ["api".to_owned(), "vendor".to_owned()];
    Schema::compile(&Shop, &files, &paths).expect("shop.proto compiles")
}

/// How much of its definition the server lets clients see.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reflect {
    /// Both v1 and v1alpha.
    #[default]
    Both,
    OnlyAlpha,
    Off,
    /// Only answers when there is `authorization` metadata.
    NeedsLogin,
    /// Adds a service written with protobuf editions.
    Editions,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct GrpcSetup {
    pub reflect: Reflect,
    pub tls: bool,
    /// Requires a client certificate issued by the server's CA. Needs `tls`.
    pub client_certificate: bool,
}

/// A call the server received.
#[derive(Clone, Debug, Default)]
pub struct GrpcCall {
    /// `/shop.v1.Orders/Echo`.
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub messages: Vec<Bytes>,
    /// The client has finished sending.
    pub finished: bool,
    /// The client cancelled the stream.
    pub cancelled: bool,
}

impl GrpcCall {
    pub fn header(&self, name: &str) -> Option<&str> {
        let found = self.headers.iter().find(|(key, _)| key == name);
        found.map(|(_, value)| value.as_str())
    }
}

struct State {
    setup: GrpcSetup,
    schema: Schema,
    calls: Mutex<Vec<GrpcCall>>,
}

impl State {
    fn calls(&self) -> MutexGuard<'_, Vec<GrpcCall>> {
        self.calls.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub struct GrpcServer {
    address: SocketAddr,
    state: Arc<State>,
    certificates: Option<GrpcCertificates>,
    stop: Option<oneshot::Sender<()>>,
}

impl GrpcServer {
    /// No TLS, reflection on.
    pub fn start() -> Self {
        Self::start_with(GrpcSetup::default())
    }

    pub fn start_with(setup: GrpcSetup) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind a port on 127.0.0.1");
        listener
            .set_nonblocking(true)
            .expect("set the socket to non-blocking");
        let address = listener.local_addr().expect("read the bound address");
        let state = Arc::new(State {
            setup,
            schema: shop_schema(),
            calls: Mutex::default(),
        });
        let certificates = setup.tls.then(GrpcCertificates::generate);
        let acceptor = certificates
            .as_ref()
            .map(|certificates| certificates.acceptor(setup.client_certificate));
        let (stop, stopped) = oneshot::channel();
        let shared = state.clone();
        thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("build a runtime for the gRPC server");
            runtime.block_on(async move {
                let listener =
                    tokio::net::TcpListener::from_std(listener).expect("adopt the socket");
                tokio::select! {
                    () = accept(listener, shared, acceptor) => {}
                    _ = stopped => {}
                }
            });
        });
        Self {
            address,
            state,
            certificates,
            stop: Some(stop),
        }
    }

    /// `127.0.0.1:port`.
    pub fn host(&self) -> String {
        self.address.to_string()
    }

    /// The address with `grpc://` or `grpcs://`.
    pub fn url(&self) -> String {
        let scheme = if self.certificates.is_some() {
            "grpcs"
        } else {
            "grpc"
        };
        format!("{scheme}://{}", self.address)
    }

    pub fn calls(&self) -> Vec<GrpcCall> {
        self.state.calls().clone()
    }

    /// Only when the server uses TLS.
    pub fn certificates(&self) -> Option<&GrpcCertificates> {
        self.certificates.as_ref()
    }
}

impl Drop for GrpcServer {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
    }
}

async fn accept(
    listener: tokio::net::TcpListener,
    state: Arc<State>,
    acceptor: Option<openssl::ssl::SslAcceptor>,
) {
    while let Ok((stream, _)) = listener.accept().await {
        let state = state.clone();
        let acceptor = acceptor.clone();
        tokio::spawn(async move {
            match acceptor {
                None => serve(stream, state).await,
                Some(acceptor) => {
                    if let Some(stream) = tls::accept(&acceptor, stream).await {
                        serve(stream, state).await;
                    }
                }
            }
        });
    }
}

async fn serve<S>(stream: S, state: Arc<State>)
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    let Ok(mut connection) = h2::server::handshake(stream).await else {
        return;
    };
    while let Some(Ok((request, respond))) = connection.accept().await {
        tokio::spawn(orders::handle(state.clone(), request, respond));
    }
}

/// Lets tests share the stream type of a TCP connection.
pub(super) type Tcp = TcpStream;
