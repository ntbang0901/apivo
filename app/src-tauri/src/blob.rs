use std::borrow::Cow;

use percent_encoding::percent_decode_str;
use s1post_service::App;
use tauri::http::{Request, Response, StatusCode, header};

/// Cannot be called `blob`, which WebKit reserves for itself.
pub const SCHEME: &str = "s1blob";

type Body = Cow<'static, [u8]>;

/// Feeds a response body straight into image tags, preview frames and players, without going through JSON.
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
    // On Linux the app's page must be able to read audio and video itself. A page returned by a server
    // has a different origin, so it still cannot.
    if cfg!(target_os = "linux") {
        response = response.header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "tauri://localhost");
    }
    // The content type is text set by a foreign server and may not be valid in a header.
    response
        .body(reply.body.to_vec().into())
        .unwrap_or_else(|_| empty(StatusCode::UNSUPPORTED_MEDIA_TYPE))
}

fn empty(status: StatusCode) -> Response<Body> {
    let mut response = Response::new(Body::default());
    *response.status_mut() = status;
    response
}
