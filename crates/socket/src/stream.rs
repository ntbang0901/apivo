use tokio::io::{AsyncRead, AsyncWrite};
use tokio_tungstenite::{
    WebSocketStream,
    tungstenite::protocol::{Role, WebSocketConfig},
};

/// Reads and writes frames on a switched connection. `max_message` is the largest message accepted,
/// 0 means any size.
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
