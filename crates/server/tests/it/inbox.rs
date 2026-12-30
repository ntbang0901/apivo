//! A mail server that keeps what it is given, in the clear, behind STARTTLS or TLS from the start.

use std::{
    pin::Pin,
    sync::{Arc, Mutex},
    time::Duration,
};

use apivo_server::testing::Authority;
use openssl::ssl::{Ssl, SslAcceptor, SslFiletype, SslMethod};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader},
    net::{TcpListener, TcpStream},
};
use tokio_openssl::SslStream;

#[derive(Clone)]
pub enum Speaks {
    Plain,
    Starttls(SslAcceptor),
    Tls(SslAcceptor),
}

impl Speaks {
    /// What answers with the certificate of this authority.
    pub fn acceptor(authority: &Authority) -> SslAcceptor {
        let mut tls = SslAcceptor::mozilla_intermediate_v5(SslMethod::tls()).unwrap();
        tls.set_certificate_chain_file(authority.server_certificate())
            .unwrap();
        tls.set_private_key_file(authority.server_key(), SslFiletype::PEM)
            .unwrap();
        tls.build()
    }
}

#[derive(Clone, Default)]
pub struct Inbox {
    mails: Arc<Mutex<Vec<String>>>,
    /// Every command, each after whether it came encrypted.
    heard: Arc<Mutex<Vec<(bool, String)>>>,
}

impl Inbox {
    pub async fn serve() -> (Self, u16) {
        Self::speaking(Speaks::Plain).await
    }

    pub async fn speaking(speaks: Speaks) -> (Self, u16) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let inbox = Self::default();
        let keep = inbox.clone();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let (keep, speaks) = (keep.clone(), speaks.clone());
                tokio::spawn(async move { keep.connection(stream, speaks).await });
            }
        });
        (inbox, port)
    }

    async fn connection(&self, stream: TcpStream, speaks: Speaks) {
        match speaks {
            Speaks::Plain => {
                self.talk(stream, true, false, false).await;
            }
            Speaks::Starttls(tls) => {
                if let Some(stream) = self.talk(stream, true, false, true).await
                    && let Some(stream) = encrypted(stream, &tls).await
                {
                    self.talk(stream, false, true, false).await;
                }
            }
            Speaks::Tls(tls) => {
                if let Some(stream) = encrypted(stream, &tls).await {
                    self.talk(stream, true, true, false).await;
                }
            }
        }
    }

    /// Answers until the client leaves, or gives the stream back to be encrypted.
    async fn talk<S: AsyncRead + AsyncWrite + Unpin>(
        &self,
        stream: S,
        greet: bool,
        secure: bool,
        offers_starttls: bool,
    ) -> Option<S> {
        let mut stream = BufReader::new(stream);
        if greet {
            stream.write_all(b"220 test\r\n").await.ok()?;
        }
        let mut data: Option<String> = None;
        loop {
            let mut line = String::new();
            if stream.read_line(&mut line).await.ok()? == 0 {
                return None;
            }
            let line = line.trim_end_matches(['\r', '\n']);
            let answer = match &mut data {
                Some(body) if line != "." => {
                    body.push_str(line);
                    body.push('\n');
                    continue;
                }
                Some(_) => {
                    self.mails.lock().unwrap().extend(data.take());
                    "250 kept"
                }
                None => {
                    self.heard.lock().unwrap().push((secure, line.to_owned()));
                    match line.split(' ').next().unwrap_or_default() {
                        "EHLO" if offers_starttls => "250-test\r\n250 STARTTLS",
                        "EHLO" => "250-test\r\n250 AUTH PLAIN",
                        "STARTTLS" if offers_starttls => {
                            stream.write_all(b"220 go on\r\n").await.ok()?;
                            return Some(stream.into_inner());
                        }
                        "AUTH" => "235 in",
                        "DATA" => {
                            data = Some(String::new());
                            "354 go on"
                        }
                        "QUIT" => "221 bye",
                        _ => "250 ok",
                    }
                }
            };
            stream
                .write_all(format!("{answer}\r\n").as_bytes())
                .await
                .ok()?;
        }
    }

    /// The mails so far, unfolded from quoted-printable.
    pub fn mails(&self) -> Vec<String> {
        let raw = self.mails.lock().unwrap().clone();
        raw.iter()
            .map(|mail| mail.replace("=\n", "").replace("=3D", "="))
            .collect()
    }

    pub fn heard(&self) -> Vec<(bool, String)> {
        self.heard.lock().unwrap().clone()
    }

    /// Waits for mail number `count`, then a moment longer in case there are more.
    pub async fn wait(&self, count: usize) -> Vec<String> {
        for _ in 0..200 {
            if self.mails().len() >= count {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
        self.mails()
    }
}

async fn encrypted(stream: TcpStream, tls: &SslAcceptor) -> Option<SslStream<TcpStream>> {
    let mut stream = SslStream::new(Ssl::new(tls.context()).ok()?, stream).ok()?;
    Pin::new(&mut stream).accept().await.ok()?;
    Some(stream)
}
