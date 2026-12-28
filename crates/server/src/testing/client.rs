//! The test client: an HTTPS connection that recognizes the server by fingerprint, and a caller.

use std::{net::SocketAddr, pin::Pin};

use http_body_util::{BodyExt, Full};
use hyper_util::rt::TokioIo;
use openssl::{
    hash::MessageDigest,
    ssl::{SslConnector, SslMethod, SslVerifyMode},
};
use serde_json::Value;
use tokio::net::TcpStream;
use tokio_openssl::SslStream;

use crate::random;

/// An HTTPS connection that recognizes the server by its certificate fingerprint.
#[derive(Clone)]
pub struct Client {
    address: SocketAddr,
    pin: String,
}

impl Default for Client {
    fn default() -> Self {
        Self {
            address: SocketAddr::from(([127, 0, 0, 1], 1)),
            pin: String::new(),
        }
    }
}

pub struct Reply {
    pub status: u16,
    pub headers: hyper::HeaderMap,
    pub body: Vec<u8>,
}

impl Reply {
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or(Value::Null)
    }
}

impl Client {
    pub fn new(address: SocketAddr, pin: &str) -> Self {
        Self {
            address,
            pin: pin.into(),
        }
    }

    pub async fn connect(&self) -> std::io::Result<SslStream<TcpStream>> {
        let other = |text: String| std::io::Error::other(text);
        let stream = TcpStream::connect(self.address).await?;
        let mut builder =
            SslConnector::builder(SslMethod::tls_client()).map_err(|e| other(e.to_string()))?;
        builder.set_verify(SslVerifyMode::NONE);
        let ssl = builder
            .build()
            .configure()
            .and_then(|config| config.verify_hostname(false).into_ssl("s1post"))
            .map_err(|e| other(e.to_string()))?;
        let mut stream = SslStream::new(ssl, stream).map_err(|e| other(e.to_string()))?;
        Pin::new(&mut stream)
            .connect()
            .await
            .map_err(|e| other(e.to_string()))?;
        let shown = stream
            .ssl()
            .peer_certificate()
            .and_then(|cert| cert.digest(MessageDigest::sha256()).ok())
            .map(|digest| format!("sha256:{}", random::hex(&digest)));
        if shown.as_deref() != Some(&self.pin) {
            return Err(other("the certificate fingerprint differs".into()));
        }
        Ok(stream)
    }

    /// One call on a new connection. `path` is the full path.
    pub async fn send(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: Vec<u8>,
    ) -> std::io::Result<Reply> {
        let other = |e: hyper::Error| std::io::Error::other(e);
        let stream = self.connect().await?;
        let (mut sender, connection) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
            .await
            .map_err(other)?;
        tokio::spawn(connection);
        let mut request = hyper::Request::builder()
            .method(method)
            .uri(path)
            .header("host", self.address.to_string());
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let request = request
            .body(Full::new(bytes::Bytes::from(body)))
            .map_err(std::io::Error::other)?;
        let response = sender.send_request(request).await.map_err(other)?;
        let status = response.status().as_u16();
        let headers = response.headers().clone();
        let body = response.into_body().collect().await.map_err(other)?;
        Ok(Reply {
            status,
            headers,
            body: body.to_bytes().to_vec(),
        })
    }
}

/// One caller of the server.
#[derive(Clone, Default)]
pub struct Person {
    pub account: String,
    pub login: String,
    pub password: String,
    /// Empty calls without a key.
    pub token: String,
    pub client: Client,
}

impl Person {
    /// The same person with another key.
    pub fn with(&self, token: &str) -> Person {
        Person {
            token: token.into(),
            ..self.clone()
        }
    }

    /// `path` starts after `/api/v1`.
    pub async fn call(&self, method: &str, path: &str, body: Value) -> (u16, Value) {
        let body = match body {
            Value::Null => vec![],
            body => body.to_string().into_bytes(),
        };
        let reply = self.send(method, &format!("/api/v1{path}"), body).await;
        (reply.status, reply.json())
    }

    pub async fn get(&self, path: &str) -> (u16, Value) {
        self.call("GET", path, Value::Null).await
    }

    /// Calls with a full path and a raw body.
    pub async fn send(&self, method: &str, path: &str, body: Vec<u8>) -> Reply {
        let bearer = format!("Bearer {}", self.token);
        let headers: &[(&str, &str)] = match self.token.is_empty() {
            true => &[],
            false => &[("authorization", &bearer)],
        };
        self.client
            .send(method, path, headers, body)
            .await
            .expect("call the server")
    }
}
