//! Receives the browser coming back after sign-in.

use std::time::Duration;

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::{mpsc, oneshot},
    task::JoinSet,
    time::timeout,
};

use super::{Returned, page, port::Door};

/// The longest answer is a few thousand bytes, even with an ID token.
const MOST: usize = 256 * 1024;
const SLOW: Duration = Duration::from_secs(10);

/// Runs until dropped. A page being answered is still sent completely.
pub(in crate::domain) async fn serve(
    mut door: Door,
    path: String,
    answers: mpsc::Sender<Returned>,
    english: bool,
) {
    let mut doors = JoinSet::new();
    for listener in std::mem::take(&mut door.listeners) {
        doors.spawn(accept(listener, path.clone(), answers.clone(), english));
    }
    while doors.join_next().await.is_some() {}
}

async fn accept(
    listener: TcpListener,
    path: String,
    answers: mpsc::Sender<Returned>,
    english: bool,
) {
    while let Ok((stream, _)) = listener.accept().await {
        let (path, answers) = (path.clone(), answers.clone());
        tokio::spawn(talk(stream, path, answers, english));
    }
}

async fn talk(mut stream: TcpStream, path: String, answers: mpsc::Sender<Returned>, english: bool) {
    // Browsers often open connections ahead and leave them idle.
    let Ok(Some(request)) = timeout(SLOW, read(&mut stream)).await else {
        return;
    };
    let (status, html) = reply(request, &path, answers, english).await;
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n",
        html.len()
    );
    let _ = stream.write_all(head.as_bytes()).await;
    let _ = stream.write_all(html.as_bytes()).await;
    let _ = stream.shutdown().await;
}

pub(crate) struct Request {
    pub method: String,
    pub target: String,
    pub body: String,
}

pub(crate) async fn read(stream: &mut TcpStream) -> Option<Request> {
    let mut data = vec![];
    let end = loop {
        if let Some(at) = data.windows(4).position(|part| part == b"\r\n\r\n") {
            break at + 4;
        }
        more(stream, &mut data).await?;
    };
    let head = String::from_utf8_lossy(&data[..end]).into_owned();
    let mut lines = head.lines();
    let mut first = lines.next()?.split(' ');
    let (method, target) = (first.next()?.to_owned(), first.next()?.to_owned());
    let length = lines
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, value)| value.trim().parse().ok())
        .unwrap_or(0_usize);
    while data.len() - end < length {
        more(stream, &mut data).await?;
    }
    let body = String::from_utf8_lossy(&data[end..]).into_owned();
    Some(Request {
        method,
        target,
        body,
    })
}

async fn more(stream: &mut TcpStream, data: &mut Vec<u8>) -> Option<()> {
    let read = stream.read_buf(data).await.ok()?;
    (read > 0 && data.len() <= MOST).then_some(())
}

async fn reply(
    request: Request,
    path: &str,
    answers: mpsc::Sender<Returned>,
    english: bool,
) -> (&'static str, String) {
    let Request {
        method,
        target,
        body,
    } = request;
    let (own, query) = target.split_once('?').unwrap_or((&target, ""));
    if own != path {
        return ("404 Not Found", page::other(english));
    }
    let address = match method.as_str() {
        // Implicit flow returns the token after #, which the browser does not send. This page reads
        // it and sends it back.
        "GET" if !mentions_answer(query) => return ("200 OK", page::forward(english)),
        "GET" => target.clone(),
        // From the page above, or a provider using response_mode=form_post.
        "POST" => format!("{own}?{body}"),
        _ => return ("405 Method Not Allowed", page::other(english)),
    };
    let (reply, result) = oneshot::channel();
    if answers.send(Returned { address, reply }).await.is_err() {
        return ("410 Gone", page::over(english));
    }
    match result.await {
        Ok(Ok(())) => ("200 OK", page::done(english)),
        Ok(Err(refusal)) => ("400 Bad Request", page::failed(english, &refusal)),
        Err(_) => ("410 Gone", page::over(english)),
    }
}

fn mentions_answer(query: &str) -> bool {
    let names = query.split('&').filter_map(|pair| pair.split('=').next());
    let known = ["code", "error", "access_token", "id_token"];
    names.into_iter().any(|name| known.contains(&name))
}
