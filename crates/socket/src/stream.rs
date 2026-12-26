use tokio::io::{AsyncRead, AsyncWrite};
use tokio_tungstenite::{
    WebSocketStream,
    tungstenite::protocol::{Role, WebSocketConfig},
};

/// Đọc và ghi khung trên một kết nối đã đổi giao thức. `max_message` là cỡ tin lớn nhất chịu nhận,
/// 0 là mọi cỡ.
pub async fn stream<S>(io: S, max_message: usize) -> WebSocketStream<S>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let limit = (max_message > 0).then_some(max_message);
    let config = WebSocketConfig::default()
        .max_message_size(limit)
        .max_frame_size(limit);
    WebSocketStream::from_raw_socket(io, Role::Client, Some(config)).await
}
