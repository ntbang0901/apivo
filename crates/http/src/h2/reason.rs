//! Đổi lỗi HTTP/2 thành câu tiếng Việt, và quyết định có được gửi lại không.

use h2::Reason;

use crate::{
    HttpError,
    error::tagged,
    failure::{Advice, Failure},
    net::read_error,
};

/// `answered` là server đã trả lời bằng HTTP/2 rồi, nên không thể nghi nó chỉ nói HTTP/1.1.
pub(crate) fn failure(error: h2::Error, host: &str, answered: bool) -> Failure {
    let advice = match error.reason() {
        Some(Reason::HTTP_1_1_REQUIRED) if error.is_remote() => Advice::UseHttp1,
        Some(Reason::REFUSED_STREAM) if error.is_remote() => Advice::NotProcessed,
        Some(Reason::NO_ERROR) if error.is_go_away() => Advice::NotProcessed,
        // GOAWAY chỉ làm hỏng những stream mà server ghi là chưa xử lý.
        _ if error.is_go_away() && error.is_remote() => Advice::Stale,
        _ if error.is_go_away() || error.is_io() => Advice::Unknown,
        _ => Advice::GiveUp,
    };
    let error = match error.reason() {
        Some(reason) if error.is_remote() => {
            let (what, code) = if error.is_go_away() {
                ("đóng kết nối", "ERR_HTTP2_SESSION_ERROR")
            } else {
                ("hủy stream", "ERR_HTTP2_STREAM_ERROR")
            };
            let why = meaning(reason);
            HttpError::protocol(&format!("server {what} HTTP/2: {why} [{reason:?}]"), code)
        }
        Some(reason) => {
            let hint = if answered {
                ""
            } else {
                ", có thể server chỉ nói HTTP/1.1"
            };
            HttpError::Protocol(tagged(
                &format!("dữ liệu không đúng chuẩn HTTP/2{hint} [{reason:?}]"),
                "ERR_HTTP2_ERROR",
            ))
        }
        None if error.is_io() => error
            .into_io()
            .map_or(HttpError::Closed, |io| read_error(io, host)),
        None => HttpError::Protocol(tagged(&format!("lỗi HTTP/2: {error}"), "ERR_HTTP2_ERROR")),
    };
    Failure { error, advice }
}

fn meaning(reason: Reason) -> &'static str {
    match reason {
        Reason::NO_ERROR => "không nói lý do",
        Reason::PROTOCOL_ERROR => "nó cho rằng request sai giao thức",
        Reason::INTERNAL_ERROR => "server gặp lỗi bên trong",
        Reason::FLOW_CONTROL_ERROR => "nó cho rằng dữ liệu gửi quá mức cho phép",
        Reason::SETTINGS_TIMEOUT => "nó chờ xác nhận cài đặt quá lâu",
        Reason::STREAM_CLOSED => "stream đã đóng",
        Reason::FRAME_SIZE_ERROR => "nó không nhận khung có cỡ này",
        Reason::REFUSED_STREAM => "server từ chối, chưa xử lý request",
        Reason::CANCEL => "server không cần nữa",
        Reason::COMPRESSION_ERROR => "nó không giải nén được header",
        Reason::CONNECT_ERROR => "kết nối tới đích bị đứt",
        Reason::ENHANCE_YOUR_CALM => "nó cho rằng ta gửi quá nhiều",
        Reason::INADEQUATE_SECURITY => "TLS không đủ an toàn theo yêu cầu của nó",
        Reason::HTTP_1_1_REQUIRED => "server đòi dùng HTTP/1.1",
        _ => "mã lạ",
    }
}
