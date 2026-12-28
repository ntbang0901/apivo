//! WebSocket server for tests. The handshake is written by hand so that non-conforming replies can
//! be tested too.
//!
//! The path picks the behaviour: `/echo`, `/headers`, `/403`, `/silent`, `/redirect`, `/digest`,
//! `/wrong-accept`, `/protocol`, `/early`, `/binary`, `/broken`, `/ping`, `/cut`,
//! `/expired` (cuts off the first time, replies 401 from then on), `/mute` (receives, never answers),
//! `/close?code=&reason=` and `/flood?n=&size=`.

use std::{
    io::{self, BufReader, Read, Write},
    net::{Shutdown, SocketAddr, TcpListener, TcpStream},
    sync::{Arc, Mutex},
    thread,
};

use base64::{Engine, engine::general_purpose::STANDARD};
use openssl::sha::sha1;
use serde_json::json;
use tungstenite::{
    Message, WebSocket,
    protocol::{CloseFrame, Role, frame::coding::CloseCode},
};

use crate::{Recorded, connection::read_request, lock};

const GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

/// Runs until the test process ends.
pub struct SocketServer {
    address: SocketAddr,
    requests: Arc<Mutex<Vec<Recorded>>>,
    closes: Closes,
}

type Closes = Arc<Mutex<Vec<u16>>>;

impl SocketServer {
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind a port on 127.0.0.1");
        let address = listener.local_addr().expect("read the bound address");
        let requests = Arc::new(Mutex::new(vec![]));
        let closes = Closes::default();
        let (shared, heard) = (Arc::clone(&requests), Arc::clone(&closes));
        thread::spawn(move || {
            for (index, stream) in listener.incoming().flatten().enumerate() {
                let (shared, heard) = (shared.clone(), heard.clone());
                thread::spawn(move || {
                    let _ = serve(&stream, index, &shared, &heard);
                });
            }
        });
        Self {
            address,
            requests,
            closes,
        }
    }

    /// Close codes of the close frames the client sent.
    pub fn closes(&self) -> Vec<u16> {
        lock(&self.closes).clone()
    }

    pub fn url(&self, path: &str) -> String {
        format!("ws://{}{path}", self.address)
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// Upgrade requests received.
    pub fn requests(&self) -> Vec<Recorded> {
        lock(&self.requests).clone()
    }
}

fn serve(
    stream: &TcpStream,
    index: usize,
    log: &Mutex<Vec<Recorded>>,
    closes: &Mutex<Vec<u16>>,
) -> io::Result<()> {
    let mut reader = BufReader::new(stream);
    while let Some(request) = read_request(&mut reader, index)? {
        lock(log).push(request.clone());
        let target = request.target().to_owned();
        let (path, query) = target.split_once('?').unwrap_or((&target, ""));
        match path {
            "/403" => {
                // Non-ASCII on purpose in this body and header, and in the frames below.
                let body = "không được vào";
                answer(stream, "403 Forbidden", &[("X-Why", "thử")], body)?;
            }
            "/redirect" => answer(stream, "302 Found", &[("Location", "/echo")], "")?,
            "/expired" if lock(log).len() > 1 => {
                answer(stream, "401 Unauthorized", &[], "phiên hết hạn")?;
            }
            "/digest" if request.header("Authorization").is_none() => {
                let ask = r#"Digest realm="may", nonce="abc", qop="auth""#;
                answer(stream, "401 Unauthorized", &[("WWW-Authenticate", ask)], "")?;
            }
            "/silent" => {
                let _ = (&*stream).read_to_end(&mut vec![]);
                return Ok(());
            }
            _ => return talk(stream, path, query, &request, closes),
        }
    }
    Ok(())
}

fn answer(
    mut stream: &TcpStream,
    status: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> io::Result<()> {
    let mut head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\n", body.len());
    for (name, value) in headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    stream.write_all(format!("{head}\r\n{body}").as_bytes())
}

fn talk(
    mut stream: &TcpStream,
    path: &str,
    query: &str,
    request: &Recorded,
    closes: &Mutex<Vec<u16>>,
) -> io::Result<()> {
    let key = request.header("Sec-WebSocket-Key").unwrap_or_default();
    let accept = match path {
        "/wrong-accept" => "wrong".to_owned(),
        _ => STANDARD.encode(sha1(format!("{key}{GUID}").as_bytes())),
    };
    let mut head = format!(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Accept: {accept}\r\n"
    );
    if path == "/protocol" {
        let asked = request.header("Sec-WebSocket-Protocol").unwrap_or_default();
        let chosen = asked.split(',').next().unwrap_or_default().trim();
        head.push_str(&format!("Sec-WebSocket-Protocol: {chosen}\r\n"));
    }
    let mut first = format!("{head}\r\n").into_bytes();
    if path == "/early" {
        // The text frame goes out in the same write as the handshake reply.
        let text = "chào".as_bytes();
        first.extend_from_slice(&[0x81, text.len() as u8]);
        first.extend_from_slice(text);
    }
    stream.write_all(&first)?;

    let socket = WebSocket::from_raw_socket(stream, Role::Server, None);
    converse(socket, stream, path, query, request, closes).map_err(io::Error::other)
}

fn converse(
    mut socket: WebSocket<&TcpStream>,
    stream: &TcpStream,
    path: &str,
    query: &str,
    request: &Recorded,
    closes: &Mutex<Vec<u16>>,
) -> Result<(), tungstenite::Error> {
    let asked = |name: &str| {
        let pairs = query.split('&').filter_map(|pair| pair.split_once('='));
        pairs
            .filter(|(key, _)| *key == name)
            .map(|(_, value)| value)
            .next()
    };
    let number = |name: &str| asked(name).and_then(|value| value.parse().ok());
    match path {
        "/headers" => {
            let pairs: Vec<_> = request
                .headers
                .iter()
                .map(|(name, value)| json!([name, value]))
                .collect();
            let told = json!({ "target": request.target(), "headers": pairs });
            socket.send(Message::text(told.to_string()))?;
        }
        "/binary" => socket.send(Message::binary(vec![0, 255, 128]))?,
        // A text frame carrying bytes that are not UTF-8.
        "/broken" => (&*stream).write_all(&[0x81, 0x02, 0xff, 0xfe])?,
        "/ping" => socket.send(Message::Ping("còn đó".into()))?,
        "/mute" => {
            let _ = (&*stream).read(&mut [0; 64]);
            let _ = stream.shutdown(Shutdown::Both);
            return Ok(());
        }
        "/cut" | "/expired" => {
            socket.send(Message::text("một"))?;
            let _ = stream.shutdown(Shutdown::Both);
            return Ok(());
        }
        "/close" => {
            let code = number("code").unwrap_or(1000) as u16;
            let reason = asked("reason").unwrap_or_default().to_owned();
            socket.close(Some(CloseFrame {
                code: CloseCode::from(code),
                reason: reason.into(),
            }))?;
        }
        "/flood" => {
            let text = "x".repeat(number("size").unwrap_or(10));
            for _ in 0..number("n").unwrap_or(1) {
                socket.write(Message::text(text.clone()))?;
            }
            socket.flush()?;
        }
        _ => {}
    }
    loop {
        match socket.read()? {
            message @ (Message::Text(_) | Message::Binary(_)) => socket.send(message)?,
            Message::Close(Some(frame)) => lock(closes).push(frame.code.into()),
            Message::Pong(data) if path == "/ping" => {
                let text = format!("đã nhận pong {}", String::from_utf8_lossy(&data));
                socket.send(Message::text(text))?;
            }
            _ => {}
        }
    }
}
