//! Digest and NTLM sent for real through s1post-http to a server that verifies the signature itself.

#[allow(dead_code)]
mod common;

use std::{
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicU64, AtomicUsize, Ordering},
    },
    time::{Duration, SystemTime},
};

use common::*;
use openssl::{
    hash::{MessageDigest, hash},
    pkey::PKey,
    sign::Signer as Mac,
};
use s1post_auth::{SignContext, Signer, Verdict};
use s1post_core::{Auth, Request};
use s1post_http::{Client, ClientConfig, ConnectionUse, SendOptions};
use serde_json::json;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    task::JoinSet,
};

const USER: &str = "Nguyễn";
const PASSWORD: &str = "mật khẩu \"é\"";
/// MD4 of the password above in UTF-16LE, computed with `openssl dgst -md4`.
const PASSWORD_MD4: &str = "1b22a9a974c3f195a52b138101eca160";

struct Received {
    method: String,
    target: String,
    authorization: Option<String>,
    body: Vec<u8>,
}

struct Conn {
    stream: TcpStream,
    buffer: Vec<u8>,
}

impl Conn {
    async fn request(&mut self) -> Option<Received> {
        loop {
            let end = self.buffer.windows(4).position(|w| w == b"\r\n\r\n");
            if let Some(end) = end {
                let head = String::from_utf8(self.buffer[..end].to_vec()).unwrap();
                let header = |name: &str| {
                    let mut lines = head.lines().filter_map(|line| line.split_once(": "));
                    let found = lines.find(|(known, _)| known.eq_ignore_ascii_case(name));
                    found.map(|(_, value)| value.to_string())
                };
                let length = header("Content-Length").map_or(0, |text| text.parse().unwrap());
                let whole = end + 4 + length;
                if self.buffer.len() >= whole {
                    let mut first = head.split(' ').map(str::to_string);
                    let received = Received {
                        method: first.next()?,
                        target: first.next()?,
                        authorization: header("Authorization"),
                        body: self.buffer[end + 4..whole].to_vec(),
                    };
                    self.buffer.drain(..whole);
                    return Some(received);
                }
            }
            if self.stream.read_buf(&mut self.buffer).await.ok()? == 0 {
                return None;
            }
        }
    }

    async fn answer(&mut self, status: u16, headers: &str) {
        let reply = format!("HTTP/1.1 {status} X\r\n{headers}Content-Length: 0\r\n\r\n");
        let _ = self.stream.write_all(reply.as_bytes()).await;
    }
}

struct Server {
    addr: SocketAddr,
    connections: Arc<AtomicUsize>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn server<F, Fut>(handler: F) -> Server
where
    F: Fn(Conn) -> Fut + Send + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let connections = Arc::new(AtomicUsize::new(0));
    let count = connections.clone();
    let task = tokio::spawn(async move {
        let mut running = JoinSet::new();
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            count.fetch_add(1, Ordering::SeqCst);
            running.spawn(handler(Conn {
                stream,
                buffer: vec![],
            }));
        }
    });
    Server {
        addr,
        connections,
        task,
    }
}

/// Sends as the app would: sign a copy, send, look at the response, until done. Returns the final status
/// code and the number of sends.
async fn run(client: &Client, auth: &Auth, original: &Request, pin: u64) -> (u16, usize) {
    run_pausing(client, auth, original, pin, Duration::ZERO).await
}

/// Waits `pause` before each following send.
async fn run_pausing(
    client: &Client,
    auth: &Auth,
    original: &Request,
    pin: u64,
    pause: Duration,
) -> (u16, usize) {
    static NONCE: AtomicU64 = AtomicU64::new(0);
    let nonce = |length: usize| {
        let next = NONCE.fetch_add(1, Ordering::Relaxed);
        format!("{next:0length$}")
    };
    let mut signer = Signer::new(auth).unwrap();
    let options = SendOptions {
        connection: match signer.needs_pinned_connection() {
            true => ConnectionUse::Pinned(pin),
            false => ConnectionUse::Shared,
        },
        timeout: Some(Duration::from_secs(10)),
        ..SendOptions::default()
    };
    for turn in 1..10 {
        let mut request = original.clone();
        let context = SignContext {
            now: SystemTime::now(),
            nonce: &nonce,
        };
        signer.sign(&mut request, &context).unwrap();
        let exchange = client.send(request.clone(), &options).await.unwrap();
        let response = exchange.response();
        if signer.review(&request, response).unwrap() == Verdict::Done {
            return (response.status, turn);
        }
        tokio::time::sleep(pause).await;
    }
    panic!("signing again never stops");
}

fn client() -> Client {
    Client::new(ClientConfig::default()).unwrap()
}

fn login(kind: &str, password: &str) -> Auth {
    auth(
        kind,
        json!({"username": USER, "password": password, "domain": "cty"}),
    )
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The value of one field in the Digest header.
fn field<'a>(header: &'a str, name: &str) -> &'a str {
    let start = header.find(&format!("{name}=")).unwrap() + name.len() + 1;
    let rest = &header[start..];
    match rest.strip_prefix('"') {
        Some(quoted) => quoted.split('"').next().unwrap(),
        None => rest.split(',').next().unwrap(),
    }
}

/// Whether the password matches for this nonce (RFC 7616 section 3.4.1, SHA-256 and auth-int).
fn digest_is_right(request: &Received, nonce: &str) -> bool {
    let header = request.authorization.as_deref().unwrap();
    let h = |data: &[u8]| hex(&hash(MessageDigest::sha256(), data).unwrap());
    let get = |name| field(header, name);
    let a1 = h(format!("{USER}:khu vực:{PASSWORD}").as_bytes());
    let body = h(&request.body);
    let a2 = h(format!("{}:{}:{body}", request.method, request.target).as_bytes());
    let (nc, cnonce) = (get("nc"), get("cnonce"));
    let expected = h(format!("{a1}:{nonce}:{nc}:{cnonce}:auth-int:{a2}").as_bytes());
    nc == "00000001"
        && get("uri") == request.target
        && get("nonce") == nonce
        && get("response") == expected
}

#[tokio::test]
async fn digest_survives_a_nonce_that_expires_midway() {
    let server = server(|mut conn| async move {
        let ask = |nonce: &str, more: &str| {
            format!(
                "WWW-Authenticate: Digest realm=\"khu vực\", nonce=\"{nonce}\", \
                 qop=\"auth-int\", algorithm=SHA-256{more}\r\n"
            )
        };
        while let Some(request) = conn.request().await {
            assert_eq!(request.body, "nội dung".as_bytes());
            let used = request.authorization.as_deref().map(|h| field(h, "nonce"));
            match used {
                None => conn.answer(401, &ask("first", "")).await,
                Some("first") => conn.answer(401, &ask("second", ", stale=true")).await,
                Some(_) if digest_is_right(&request, "second") => conn.answer(200, "").await,
                Some(_) => conn.answer(401, &ask("third", "")).await,
            }
        }
    })
    .await;
    let mut original = request("POST", &format!("http://{}/t%C3%AAn?q=%C3%A9", server.addr));
    original.body = "nội dung".to_string().into();
    let client = client();
    let right = run(&client, &login("digest", PASSWORD), &original, 0).await;
    assert_eq!(right, (200, 3));
    let wrong = run(&client, &login("digest", "sai"), &original, 0).await;
    assert_eq!(wrong, (401, 3));
}

const TARGET_INFO: &[u8] = b"\x02\0\x06\0C\0T\0Y\0\0\0\0\0";

fn ntlm_challenge(nonce: u64) -> String {
    let mut message = b"NTLMSSP\0\x02\0\0\0".to_vec();
    message.extend([0; 8]);
    message.extend(0xa289_8205_u32.to_le_bytes());
    message.extend(nonce.to_le_bytes());
    message.extend([0; 8]);
    let length = (TARGET_INFO.len() as u16).to_le_bytes();
    message.extend([length, length].concat());
    message.extend(48u32.to_le_bytes());
    message.extend(TARGET_INFO);
    format!("WWW-Authenticate: NTLM {}\r\n", base64_text(&message))
}

/// Whether the password matches for this nonce (NTLMv2, MS-NLMP 3.3.2).
fn ntlm_is_right(message: &[u8], nonce: u64) -> bool {
    let part = |at: usize| {
        let length = u16::from_le_bytes([message[at], message[at + 1]]) as usize;
        let offset = u32::from_le_bytes(message[at + 4..at + 8].try_into().unwrap()) as usize;
        &message[offset..offset + length]
    };
    let wide = |text: &str| -> Vec<u8> { text.encode_utf16().flat_map(u16::to_le_bytes).collect() };
    let hmac = |key: &[u8], data: &[u8]| {
        let key = PKey::hmac(key).unwrap();
        let mut mac = Mac::new(MessageDigest::md5(), &key).unwrap();
        mac.sign_oneshot_to_vec(data).unwrap()
    };
    let password: Vec<u8> = (0..32)
        .step_by(2)
        .map(|at| u8::from_str_radix(&PASSWORD_MD4[at..at + 2], 16).unwrap())
        .collect();
    let key = hmac(&password, &wide("NGUYỄNCTY"));
    let (proof, blob) = part(20).split_at(16);
    proof == hmac(&key, &[&nonce.to_le_bytes(), blob].concat())
        && part(28) == wide("CTY")
        && part(36) == wide(USER)
}

/// Where the server closes the connection during the handshake.
#[derive(Clone, Copy, PartialEq)]
enum Drops {
    Never,
    /// After the first rejection, when there is nothing to lose yet.
    AfterRefusal,
    /// Right after giving the challenge: the answer arrives on a connection that does not know that challenge.
    AfterChallenge,
}

/// A challenge is only valid on the very connection that received it, as in IIS.
async fn ntlm_server(drops: Drops) -> Server {
    static NEXT: AtomicU64 = AtomicU64::new(0x0123_4567_89ab_cdef);
    server(move |mut conn| async move {
        let mut challenge = None;
        while let Some(request) = conn.request().await {
            assert_eq!(request.body, "nội dung".as_bytes());
            let message = request.authorization.map(|header| {
                let token = header.strip_prefix("NTLM ").unwrap();
                unbase64(token)
            });
            let kind = message.as_ref().map(|message| message[8]);
            match (kind, challenge.take(), &message) {
                (Some(1), ..) => {
                    let nonce = NEXT.fetch_add(1, Ordering::Relaxed);
                    challenge = Some(nonce);
                    conn.answer(401, &ntlm_challenge(nonce)).await;
                    if drops == Drops::AfterChallenge {
                        return;
                    }
                }
                (Some(3), Some(nonce), Some(message)) if ntlm_is_right(message, nonce) => {
                    conn.answer(200, "").await;
                }
                _ => {
                    conn.answer(401, "WWW-Authenticate: NTLM\r\n").await;
                    if drops == Drops::AfterRefusal {
                        return;
                    }
                }
            }
        }
    })
    .await
}

fn ntlm_request(server: &Server) -> Request {
    let mut original = request("POST", &format!("http://{}/", server.addr));
    original.body = "nội dung".to_string().into();
    original
}

#[tokio::test]
async fn ntlm_handshake_stays_on_its_own_connection() {
    let server = ntlm_server(Drops::Never).await;
    let original = ntlm_request(&server);
    let client = client();
    // Many handshakes at once: if connections got mixed, the server would recognise nobody's challenge.
    let mut running = JoinSet::new();
    for pin in 0..10 {
        let (client, original) = (client.clone(), original.clone());
        running.spawn(async move { run(&client, &login("ntlm", PASSWORD), &original, pin).await });
    }
    while let Some(result) = running.join_next().await {
        assert_eq!(result.unwrap(), (200, 3));
    }
    assert_eq!(server.connections.load(Ordering::SeqCst), 10);

    let wrong = run(&client, &login("ntlm", "sai"), &original, 0).await;
    assert_eq!(wrong, (401, 3));
    assert_eq!(server.connections.load(Ordering::SeqCst), 10);
}

#[tokio::test]
async fn ntlm_ends_cleanly_when_the_server_hangs_up() {
    for (drops, expected, connections) in [
        (Drops::AfterRefusal, (200, 3), 2),
        (Drops::AfterChallenge, (401, 3), 2),
    ] {
        let server = ntlm_server(drops).await;
        let original = ntlm_request(&server);
        // The close notice goes after the answer. Sending on before it arrives makes the system answer with an
        // RST, and a POST that got an RST must not be resent: correct, but not what is being tested.
        let pause = Duration::from_millis(100);
        let auth = login("ntlm", PASSWORD);
        let result = run_pausing(&client(), &auth, &original, 0, pause).await;
        assert_eq!(result, expected);
        assert_eq!(server.connections.load(Ordering::SeqCst), connections);
    }
}
