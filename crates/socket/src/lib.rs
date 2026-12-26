//! WebSocket trên một kết nối đã đổi giao thức. Mở kết nối là việc của HTTP client; ở đây chỉ có lời
//! bắt tay, cách đọc khung và vòng gửi nhận.

mod handshake;
mod stream;
mod talk;

pub use handshake::{Handshake, HandshakeError};
pub use stream::stream;
pub use talk::{ClosedBy, Gone, Handle, Notice, Refused, run};
pub use tokio_tungstenite::{WebSocketStream, tungstenite};
