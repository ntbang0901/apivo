//! WebSocket over a connection that already switched protocols. Opening it is the HTTP client's job; here
//! are only the handshake, frame reading and the send and receive loop.

mod handshake;
mod stream;
mod talk;

pub use handshake::{Handshake, HandshakeError};
pub use stream::stream;
pub use talk::{ClosedBy, Gone, Handle, Notice, Refused, run};
pub use tokio_tungstenite::{WebSocketStream, tungstenite};
