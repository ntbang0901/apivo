//! Signing in through the browser. This program listens on its own machine, opens the server's
//! sign-in page, and receives a code that is worth a session only together with a secret kept here.

use std::{io, time::Duration};

use apivo_wire::{ClientKind, TokenRequest};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use openssl::{rand::rand_bytes, sha::sha256};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    task::JoinSet,
    time::timeout,
};

use crate::Server;

/// The browser's request is one short line and a few headers.
const LARGEST_HEAD: usize = 16 * 1024;
const SLOW: Duration = Duration::from_secs(10);

/// A sign-in waiting for the browser to come back. Dropping it stops listening.
pub struct Browser {
    listener: TcpListener,
    verifier: String,
    state: String,
    url: String,
}

fn secret<const N: usize>() -> io::Result<String> {
    let mut bytes = [0; N];
    rand_bytes(&mut bytes).map_err(io::Error::other)?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

impl Browser {
    /// `name`: what the page and later the list of signed-in machines call this one.
    pub async fn start(server: &Server, client: ClientKind, name: &str) -> io::Result<Self> {
        // Only this machine can connect; `::1` cannot be named in the page's content policy.
        let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
        let port = listener.local_addr()?.port();
        let (verifier, state) = (secret::<32>()?, secret::<16>()?);
        let mut url = server.address.clone();
        let path = format!("{}/sign-in", url.path().trim_end_matches('/'));
        url.set_path(&path);
        url.query_pairs_mut()
            .clear()
            .append_pair("return", &format!("http://127.0.0.1:{port}/"))
            .append_pair(
                "challenge",
                &URL_SAFE_NO_PAD.encode(sha256(verifier.as_bytes())),
            )
            .append_pair("state", &state)
            .append_pair(
                "client",
                match client {
                    ClientKind::Cli => "cli",
                    _ => "app",
                },
            )
            .append_pair("name", name);
        Ok(Self {
            listener,
            verifier,
            state,
            url: url.into(),
        })
    }

    /// The page to open.
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Waits for the browser. Anything else that knocks is answered and ignored; the caller decides
    /// how long to wait.
    pub async fn back(self) -> io::Result<TokenRequest> {
        // Browsers open spare connections and leave them silent, so each is read on its own.
        let mut calls = JoinSet::new();
        loop {
            tokio::select! {
                accepted = self.listener.accept() => {
                    let (stream, _) = accepted?;
                    calls.spawn(answer(stream, self.state.clone()));
                }
                Some(done) = calls.join_next() => {
                    if let Ok(Some(code)) = done {
                        return Ok(TokenRequest { code, verifier: self.verifier });
                    }
                }
            }
        }
    }
}

/// The code, when this call is the browser coming back with the right `state`.
async fn answer(mut stream: TcpStream, state: String) -> Option<String> {
    let head = timeout(SLOW, head(&mut stream)).await.ok()??;
    let code = code_in(&head, &state);
    let (status, text) = match code {
        // Whether the sign-in works is only known once the program has traded the code.
        Some(_) => ("200 OK", "You can close this tab and go back to apivo."),
        None => ("404 Not Found", "Nothing here."),
    };
    let page =
        format!("<!doctype html>\n<meta charset=\"utf-8\">\n<title>apivo</title>\n<p>{text}</p>\n");
    let reply = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n{page}",
        page.len()
    );
    // The code already arrived; a browser that left before reading changes nothing.
    let _ = stream.write_all(reply.as_bytes()).await;
    let _ = stream.shutdown().await;
    code
}

async fn head(stream: &mut TcpStream) -> Option<String> {
    let mut data = vec![];
    while !data.windows(4).any(|part| part == b"\r\n\r\n") {
        let read = stream.read_buf(&mut data).await.ok()?;
        if read == 0 || data.len() > LARGEST_HEAD {
            return None;
        }
    }
    Some(String::from_utf8_lossy(&data).into_owned())
}

fn code_in(head: &str, state: &str) -> Option<String> {
    let query = head
        .lines()
        .next()?
        .strip_prefix("GET /?")?
        .split(' ')
        .next()?;
    let mut code = None;
    let mut is_ours = false;
    for (name, value) in url::form_urlencoded::parse(query.as_bytes()) {
        match &*name {
            "code" => code = Some(value.into_owned()),
            "state" => is_ours = value == state,
            _ => {}
        }
    }
    code.filter(|code| is_ours && !code.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_browser_with_the_right_state_is_heard() {
        let head = |line: &str| format!("{line}\r\nHost: 127.0.0.1\r\n\r\n");
        let read = |line: &str| code_in(&head(line), "s1");
        assert_eq!(read("GET /?code=abc&state=s1 HTTP/1.1"), Some("abc".into()));
        for line in [
            "GET /?code=abc&state=other HTTP/1.1",
            "GET /?code=abc HTTP/1.1",
            "GET /?state=s1 HTTP/1.1",
            "GET /?code=&state=s1 HTTP/1.1",
            "GET /favicon.ico HTTP/1.1",
            "POST /?code=abc&state=s1 HTTP/1.1",
        ] {
            assert_eq!(read(line), None, "{line}");
        }
    }
}
