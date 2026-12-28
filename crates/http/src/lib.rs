//! A hand-written HTTP client: sends header bytes exactly as typed and times each connection phase.
//!
//! One send goes through the modules in order: `client` (redirect loop), `hop` (one exchange, resent
//! when the old connection died), `route` (proxy, TLS, opening the connection), `h1` or `h2` (talking
//! to the server), `sink` (decompressing and keeping the body). `trace` records everything on the way.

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
