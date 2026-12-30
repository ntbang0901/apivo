//! The page a mailed link opens, where the new password is typed.

use axum::{
    body::to_bytes,
    extract::Request,
    http::{Method, StatusCode, header},
    response::Response,
};

use super::{LARGEST_FORM, fields, page, server_name};
use crate::{
    account::login,
    door::{Call, Endpoint, error::Trouble, foreign_origin},
};

const TITLE: &str = "Can't change the password";
const SPENT: &str = "This link was already used or has expired. Ask for a new one.";

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        Endpoint::raw_open(
            Method::GET,
            "/reset",
            "someone who forgot their password has no key, only the code in the link",
            "The page a password reset link opens",
            look,
        ),
        Endpoint::raw_open(
            Method::POST,
            "/reset",
            "someone who forgot their password has no key, only the code in the link",
            "Choose a new password from that page",
            enter,
        ),
    ]
}

/// The username the code belongs to, when it still works.
async fn holder(call: &Call, code: &str) -> Result<Option<String>, Trouble> {
    let (code, now) = (code.to_owned(), call.app.clock.now());
    let found = call
        .app
        .store
        .readers
        .read(move |db| login::code_holder(db, now, &code))
        .await;
    match found {
        Ok((_, login, _)) => Ok(Some(login)),
        Err(Trouble::Api(_)) => Ok(None),
        Err(trouble) => Err(trouble),
    }
}

async fn look(call: Call, request: Request) -> Result<Response, Trouble> {
    let given = fields(request.uri().query().unwrap_or_default().as_bytes());
    let code = given.get("code").map_or("", String::as_str);
    Ok(match holder(&call, code).await? {
        Some(login) => page::new_password(&server_name(&call), &login, code, None),
        None => page::dead_end(StatusCode::OK, TITLE, SPENT),
    })
}

async fn enter(call: Call, request: Request) -> Result<Response, Trouble> {
    if foreign_origin(&call.app, request.headers()) {
        let message = "This page was opened under another address than the server's own.";
        return Ok(page::dead_end(StatusCode::FORBIDDEN, TITLE, message));
    }
    let is_form = request
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("application/x-www-form-urlencoded"));
    let body = to_bytes(request.into_body(), LARGEST_FORM).await;
    let (true, Ok(body)) = (is_form, body) else {
        return Ok(page::dead_end(StatusCode::BAD_REQUEST, TITLE, SPENT));
    };
    let mut given = fields(&body);
    let code = given.remove("code").unwrap_or_default();
    let password = given.remove("password").unwrap_or_default();
    let again = given.remove("again").unwrap_or_default();
    let Some(login) = holder(&call, &code).await? else {
        return Ok(page::dead_end(StatusCode::OK, TITLE, SPENT));
    };
    let refused =
        |message: &str| page::new_password(&server_name(&call), &login, &code, Some(message));
    if password != again {
        return Ok(refused("The two passwords are not the same."));
    }
    match login::use_code(&call.app, call.ip, &code, password, None).await {
        Ok(()) => Ok(page::password_changed()),
        Err(Trouble::Api(error)) => Ok(refused(&error.message)),
        Err(trouble) => Err(trouble),
    }
}
