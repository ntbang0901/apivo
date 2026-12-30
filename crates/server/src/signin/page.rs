//! The pages a browser shows. No JavaScript, nothing loaded from anywhere, and every value that
//! came from outside goes through [`safe`].

use std::sync::LazyLock;

use axum::{
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};

use super::pending::Asked;

const STYLE: &str = "
:root { color-scheme: light dark; --accent: #d9480f; --line: #d4d4d4; --soft: #6b6b6b; }
@media (prefers-color-scheme: dark) { :root { --line: #3d3d3d; --soft: #a6a6a6; } }
body { font: 15px/1.5 system-ui, sans-serif; display: flex; justify-content: center; margin: 0; padding: 48px 16px; }
main { width: 100%; max-width: 340px; }
h1 { font-size: 21px; margin: 0 0 4px; }
p { margin: 0 0 16px; color: var(--soft); overflow-wrap: anywhere; }
label { display: block; margin: 0 0 12px; font-weight: 600; }
input:not([type=checkbox]) { box-sizing: border-box; display: block; width: 100%; margin-top: 4px; padding: 8px 10px; font: inherit; font-weight: 400; border: 1px solid var(--line); border-radius: 6px; }
input:not([type=checkbox]):hover { border-color: var(--soft); }
input:not([type=checkbox]):focus { border-color: var(--accent); outline: 1px solid var(--accent); }
input[hidden] { display: none; }
label.check { font-weight: 400; display: flex; gap: 8px; align-items: center; }
button { width: 100%; padding: 9px; font: inherit; font-weight: 600; color: #fff; background: var(--accent); border: 0; border-radius: 6px; cursor: pointer; }
button:hover { filter: brightness(.92); }
button:active { filter: brightness(.84); }
button:focus-visible, [type=checkbox]:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
[role=alert] { border: 1px solid var(--accent); border-radius: 6px; padding: 8px 10px; margin-bottom: 16px; color: inherit; }
";

/// Forms may only post here, and the redirect after them may only lead to this machine.
static POLICY: LazyLock<String> = LazyLock::new(|| {
    format!(
        "default-src 'none'; style-src 'sha256-{}'; form-action 'self' http://127.0.0.1:*; \
         frame-ancestors 'none'; base-uri 'none'",
        STANDARD.encode(Sha256::digest(STYLE.as_bytes()))
    )
});

pub fn safe(text: &str) -> String {
    let mut safe = String::with_capacity(text.len());
    for one in text.chars() {
        match one {
            '&' => safe.push_str("&amp;"),
            '<' => safe.push_str("&lt;"),
            '>' => safe.push_str("&gt;"),
            '"' => safe.push_str("&quot;"),
            '\'' => safe.push_str("&#39;"),
            one => safe.push(one),
        }
    }
    safe
}

/// The headers every page of the server carries.
fn guarded(mut response: Response) -> Response {
    let headers = response.headers_mut();
    let fixed = [
        (header::CONTENT_SECURITY_POLICY, POLICY.as_str()),
        // `no-referrer` would make browsers post the form with `Origin: null`.
        (header::REFERRER_POLICY, "same-origin"),
        (header::CACHE_CONTROL, "no-store"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
    ];
    for (name, value) in fixed {
        if let Ok(value) = value.parse() {
            headers.insert(name, value);
        }
    }
    response
}

/// `body` is already safe HTML.
pub fn show(status: StatusCode, title: &str, body: &str) -> Response {
    let html = format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" \
         content=\"width=device-width, initial-scale=1\">\n<title>{title}</title>\n<style>{STYLE}</style>\n\
         </head>\n<body>\n<main>\n<h1>{title}</h1>\n{body}</main>\n</body>\n</html>\n",
        title = safe(title)
    );
    let kind = [(header::CONTENT_TYPE, "text/html; charset=utf-8")];
    guarded((status, kind, html).into_response())
}

pub fn back_to(address: &str) -> Response {
    let to = [(header::LOCATION, address)];
    guarded((StatusCode::SEE_OTHER, to).into_response())
}

/// A dead end, with what to do about it.
pub fn problem(status: StatusCode, message: &str) -> Response {
    dead_end(status, "Can't sign in", message)
}

pub fn dead_end(status: StatusCode, title: &str, message: &str) -> Response {
    let body = format!("<div role=\"alert\">{}</div>\n", safe(message));
    show(status, title, &body)
}

pub fn new_password(server: &str, login: &str, code: &str, message: Option<&str>) -> Response {
    // The username travels in the form so a password manager saves the new password under it.
    let body = format!(
        "<p>For <strong>{login}</strong> on <strong>{server}</strong>.</p>\n{alert}\
         <form method=\"post\" action=\"reset\">\n{code}\
         <input name=\"login\" value=\"{login}\" autocomplete=\"username\" type=\"text\" hidden>\n\
         <label>New password<input name=\"password\" type=\"password\" \
         autocomplete=\"new-password\" minlength=\"12\" required autofocus></label>\n\
         <label>New password again<input name=\"again\" type=\"password\" \
         autocomplete=\"new-password\" required></label>\n\
         <p>At least 12 characters. You are signed out everywhere; API keys keep working.</p>\n\
         <button type=\"submit\">Change password</button>\n</form>\n",
        login = safe(login),
        server = safe(server),
        alert = alert(message),
        code = hidden("code", code),
    );
    show(StatusCode::OK, "Choose a new password", &body)
}

pub fn password_changed() -> Response {
    let body =
        "<p>Sign in with it in the app or on the command line. You can close this page.</p>\n";
    show(StatusCode::OK, "Your password is changed", body)
}

fn alert(message: Option<&str>) -> String {
    message.map_or_else(String::new, |message| {
        format!("<div role=\"alert\">{}</div>\n", safe(message))
    })
}

fn hidden(name: &str, value: &str) -> String {
    format!(
        "<input type=\"hidden\" name=\"{name}\" value=\"{}\">\n",
        safe(value)
    )
}

/// The request, carried through the form.
fn carried(asked: &Asked) -> String {
    [
        ("return", asked.back.as_str()),
        ("challenge", &asked.challenge),
        ("state", &asked.state),
        ("client", asked.client),
        ("name", &asked.name),
    ]
    .iter()
    .map(|(name, value)| hidden(name, value))
    .collect()
}

fn who(asked: &Asked, server: &str) -> String {
    let what = match asked.client {
        "cli" => "The command line",
        _ => "The app",
    };
    format!(
        "<p>{what} on <strong>{}</strong> is asking to sign in to <strong>{}</strong>.</p>\n",
        safe(&asked.name),
        safe(server)
    )
}

pub fn password(
    status: StatusCode,
    server: &str,
    asked: &Asked,
    login: &str,
    message: Option<&str>,
) -> Response {
    let checked = if asked.stay { " checked" } else { "" };
    let focus = |first: bool| if first { " autofocus" } else { "" };
    let body = format!(
        "{who}{alert}<form method=\"post\" action=\"sign-in\">\n{carried}\
         <label>Username<input name=\"login\" value=\"{login}\" autocomplete=\"username\" \
         autocapitalize=\"none\" required{first}></label>\n\
         <label>Password<input name=\"password\" type=\"password\" \
         autocomplete=\"current-password\" required{second}></label>\n\
         <label class=\"check\"><input type=\"checkbox\" name=\"stay\" value=\"on\"{checked}> \
         Stay signed in on that machine</label>\n\
         <button type=\"submit\">Sign in</button>\n</form>\n",
        who = who(asked, server),
        alert = alert(message),
        carried = carried(asked),
        first = focus(login.is_empty()),
        second = focus(!login.is_empty()),
        login = safe(login),
    );
    show(status, "Sign in", &body)
}

pub fn code(
    status: StatusCode,
    server: &str,
    asked: &Asked,
    ticket: &str,
    message: Option<&str>,
) -> Response {
    let stay = if asked.stay {
        hidden("stay", "on")
    } else {
        String::new()
    };
    let body = format!(
        "{who}{alert}<form method=\"post\" action=\"sign-in\">\n{carried}{stay}{ticket}\
         <label>Two-factor code<input name=\"code\" autocomplete=\"one-time-code\" \
         autocapitalize=\"none\" required autofocus></label>\n\
         <p>From your authenticator app, or a recovery code.</p>\n\
         <button type=\"submit\">Sign in</button>\n</form>\n",
        who = who(asked, server),
        alert = alert(message),
        carried = carried(asked),
        ticket = hidden("ticket", ticket),
    );
    show(status, "Sign in", &body)
}
