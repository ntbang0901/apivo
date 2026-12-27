//! HTTP client tự viết: gửi đúng từng byte header người dùng gõ, và đo riêng từng pha kết nối.
//!
//! Một lần gửi đi qua các module theo thứ tự: `client` (vòng redirect), `hop` (một lượt, gửi lại
//! khi kết nối cũ đã chết), `route` (proxy, TLS, mở kết nối), `h1` hoặc `h2` (nói chuyện với
//! server), `sink` (giải nén và giữ body). `trace` ghi lại mọi thứ trên đường đi.

mod body;
mod client;
mod config;
mod decode;
mod duplex;
mod error;
mod failure;
mod gate;
mod h1;
mod h2;
mod halt;
mod hop;
mod location;
mod net;
mod options;
mod pattern;
mod pool;
mod prepare;
mod proxy;
mod redirect;
mod route;
mod sink;
mod tls;
mod trace;
mod upgrade;
mod validate;

pub use client::Client;
pub use config::{
    CertSource, ClientCert, ClientConfig, ProxyConfig, ProxyKind, ProxyRule, ResolveOverride,
};
pub use duplex::{Download, Duplex, Upload};
pub use error::{HttpError, SendError};
pub use halt::Halt;
pub use options::{
    Barred, ConnectionUse, Detour, Guard, Observer, Progress, ProxyOverride, SendOptions,
    TlsVersion, VersionChoice,
};
pub use upgrade::{Upgrade, Upgraded};
