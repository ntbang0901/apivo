//! Server gRPC thật cho test: các method của `grpc/api/shop.proto`, reflection, TLS. Nói HTTP/2 bằng
//! crate `h2`, chạy trên luồng riêng nên test nào cũng dùng được.
//!
//! Request điều khiển cách trả lời bằng metadata: `x-gzip` nén tin, `x-split` gửi từng byte,
//! `x-pause-ms` nghỉ giữa các tin của `Spread`.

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

/// File định nghĩa của server, đường dẫn tương đối như trong một workspace.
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
    Schema::compile(&Shop, &files, &paths).expect("shop.proto biên dịch được")
}

/// Server cho xem định nghĩa của nó tới đâu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reflect {
    /// Cả v1 và v1alpha.
    #[default]
    Both,
    OnlyAlpha,
    Off,
    /// Chỉ trả lời khi có metadata `authorization`.
    NeedsLogin,
    /// Kèm một service viết bằng protobuf editions.
    Editions,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct GrpcSetup {
    pub reflect: Reflect,
    pub tls: bool,
    /// Đòi chứng chỉ client do CA của server cấp. Cần `tls`.
    pub client_certificate: bool,
}

/// Một lời gọi server đã nhận.
#[derive(Clone, Debug, Default)]
pub struct GrpcCall {
    /// `/shop.v1.Orders/Echo`.
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub messages: Vec<Bytes>,
    /// Client đã báo gửi xong.
    pub finished: bool,
    /// Client đã hủy stream.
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
    /// Không TLS, có reflection.
    pub fn start() -> Self {
        Self::start_with(GrpcSetup::default())
    }

    pub fn start_with(setup: GrpcSetup) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("mở cổng trên 127.0.0.1");
        listener.set_nonblocking(true).expect("đặt cổng không chặn");
        let address = listener.local_addr().expect("đọc cổng vừa mở");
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
                .expect("tạo runtime cho server gRPC");
            runtime.block_on(async move {
                let listener = tokio::net::TcpListener::from_std(listener).expect("nhận cổng");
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

    /// `127.0.0.1:cổng`.
    pub fn host(&self) -> String {
        self.address.to_string()
    }

    /// Địa chỉ kèm `grpc://` hay `grpcs://`.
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

    /// Chỉ có khi server dùng TLS.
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

/// Để test dùng chung kiểu luồng của kết nối TCP.
pub(super) type Tcp = TcpStream;
