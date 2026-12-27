use std::borrow::Cow;

use percent_encoding::percent_decode_str;
use s1post_service::App;
use tauri::http::{Request, Response, StatusCode, header};

/// Không gọi được là `blob`, vì WebKit giữ tên đó cho riêng nó.
pub const SCHEME: &str = "s1blob";

type Body = Cow<'static, [u8]>;

/// Đưa body của response thẳng vào thẻ ảnh, khung xem trước và trình phát, không qua JSON.
pub fn answer(app: Option<App>, request: &Request<Vec<u8>>) -> Response<Body> {
    let path = request.uri().path().trim_start_matches('/');
    let name = percent_decode_str(path).decode_utf8_lossy();
    let Some(blob) = app.and_then(|app| app.blob(&name)) else {
        return empty(StatusCode::NOT_FOUND);
    };
    let range = request
        .headers()
        .get(header::RANGE)
        .and_then(|value| value.to_str().ok());
    let reply = blob.reply(range);
    let mut response = Response::builder().status(reply.status);
    for (name, value) in reply.headers {
        response = response.header(name, value);
    }
    // Trang của app phải tự đọc được tiếng và phim trên Linux. Trang mà server trả về thì có nguồn gốc
    // khác, nên vẫn không đọc được.
    if cfg!(target_os = "linux") {
        response = response.header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "tauri://localhost");
    }
    // Loại nội dung là chữ do server lạ đặt, có thể không ghi được vào header.
    response
        .body(reply.body.to_vec().into())
        .unwrap_or_else(|_| empty(StatusCode::UNSUPPORTED_MEDIA_TYPE))
}

fn empty(status: StatusCode) -> Response<Body> {
    let mut response = Response::new(Body::default());
    *response.status_mut() = status;
    response
}
