//! Asks the running server on this machine for its `hello`, so a container can be checked without
//! curl in the image.

use std::{
    io::{Read, Write},
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream},
    path::Path,
    time::Duration,
};

use openssl::ssl::{SslConnector, SslMethod, SslVerifyMode};

use crate::{
    config::{Config, TlsMode},
    door::error::Trouble,
};

const PATIENCE: Duration = Duration::from_secs(5);

pub async fn health(data: &Path) -> Result<String, Trouble> {
    let config = Config::load(data)?;
    tokio::task::spawn_blocking(move || ask(&config))
        .await
        .map_err(|error| Trouble::Internal(error.to_string()))??;
    Ok("healthy".into())
}

fn ask(config: &Config) -> Result<(), Trouble> {
    let ip = match config.listen.ip() {
        IpAddr::V4(ip) if ip.is_unspecified() => Ipv4Addr::LOCALHOST.into(),
        IpAddr::V6(ip) if ip.is_unspecified() => Ipv6Addr::LOCALHOST.into(),
        ip => ip,
    };
    let server = SocketAddr::new(ip, config.listen.port());
    let down = |error: String| {
        Trouble::conflict(&format!("the server at {server} does not answer: {error}"))
    };
    let stream =
        TcpStream::connect_timeout(&server, PATIENCE).map_err(|error| down(error.to_string()))?;
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    let answered = match config.tls {
        TlsMode::Proxy => {
            // The server drops anyone but its proxies without a word, this program included.
            let proxies = &config.trusted_proxies;
            if !proxies.is_empty() && !proxies.contains(&ip) {
                return Ok(());
            }
            hello(stream)
        }
        _ => {
            // Nothing secret is sent and it is this machine, so whose certificate it is does not
            // matter here.
            let mut connector = SslConnector::builder(SslMethod::tls())?;
            connector.set_verify(SslVerifyMode::NONE);
            let stream = connector
                .build()
                .configure()?
                .verify_hostname(false)
                .connect("localhost", stream)
                .map_err(|error| down(error.to_string()))?;
            hello(stream)
        }
    };
    match answered {
        Ok(status) if status.starts_with("HTTP/1.1 200") => Ok(()),
        Ok(status) => Err(down(format!("it said {status:?}"))),
        Err(error) => Err(down(error.to_string())),
    }
}

/// The status line of the answer.
fn hello(mut stream: impl Read + Write) -> std::io::Result<String> {
    stream
        .write_all(b"GET /api/v1/hello HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")?;
    let mut start = [0; 32];
    let mut read = 0;
    while read < start.len() {
        match stream.read(&mut start[read..])? {
            0 => break,
            more => read += more,
        }
    }
    let text = String::from_utf8_lossy(&start[..read]);
    Ok(text.lines().next().unwrap_or_default().to_owned())
}
