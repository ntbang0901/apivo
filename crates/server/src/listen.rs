//! The accept loop: HTTPS (or plain HTTP behind a declared proxy), HTTP/1.1 only, every wait has a
//! deadline.

use std::{net::SocketAddr, pin::Pin, sync::Arc, time::Duration};

use axum::{Router, body::Body};
use hyper::{body::Incoming, server::conn::http1, service::service_fn};
use hyper_util::rt::{TokioIo, TokioTimer};
use openssl::ssl::Ssl;
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::{TcpListener, TcpSocket, TcpStream},
    sync::{Semaphore, watch},
    task::JoinHandle,
};
use tokio_openssl::SslStream;
use tower::ServiceExt;

use crate::{
    app::App,
    config::{TlsMode, origin},
    door::{Peer, error::Trouble},
    tls::Tls,
};

const CONNECTIONS: u32 = 2000;
const HANDSHAKE: Duration = Duration::from_secs(10);
const HEADERS: Duration = Duration::from_secs(10);
/// How long to wait for running calls before shutting down.
const LAST_CALLS: Duration = Duration::from_secs(10);

pub struct Listening {
    pub address: SocketAddr,
    app: Arc<App>,
    accepting: JoinHandle<()>,
    open: Arc<Semaphore>,
}

impl Listening {
    /// Stops accepting, answers those waiting for news at once, and waits for running calls.
    pub async fn stop(self) {
        self.app.changes.stop();
        let _ = self.accepting.await;
        let _ = tokio::time::timeout(LAST_CALLS, self.open.acquire_many(CONNECTIONS)).await;
    }
}

pub async fn listen(
    app: Arc<App>,
    router: Router,
    tls: Option<Arc<Tls>>,
) -> Result<Listening, Trouble> {
    let listener = bind(app.config.listen).map_err(|error| {
        Trouble::conflict(&format!(
            "could not listen on {}: {error}",
            app.config.listen
        ))
    })?;
    let address = listener.local_addr()?;
    // The port really open, which only the listener knows when the configuration asks for any.
    let own = match &app.config.address {
        Some(_) => app.config.address(),
        None => format!("https://{address}"),
    };
    let _ = app.origin.set(origin(&own));
    let _ = app.address.set(own);
    let open = Arc::new(Semaphore::new(CONNECTIONS as usize));
    let accepting = tokio::spawn(accept(app.clone(), listener, router, tls, open.clone()));
    Ok(Listening {
        address,
        app,
        accepting,
        open,
    })
}

/// A longer backlog than the default: the whole team reconnects at once after a restart. macOS caps
/// it at 128.
fn bind(address: SocketAddr) -> std::io::Result<TcpListener> {
    let socket = match address {
        SocketAddr::V4(_) => TcpSocket::new_v4()?,
        SocketAddr::V6(_) => TcpSocket::new_v6()?,
    };
    // After an immediate restart the old port still has connections closing.
    #[cfg(unix)]
    socket.set_reuseaddr(true)?;
    socket.bind(address)?;
    socket.listen(1024)
}

async fn accept(
    app: Arc<App>,
    listener: TcpListener,
    router: Router,
    tls: Option<Arc<Tls>>,
    open: Arc<Semaphore>,
) {
    let mut stopping = app.changes.stopping();
    let trusted = app.config.trusted_proxies.clone();
    let only_proxies = app.config.tls == TlsMode::Proxy && !trusted.is_empty();
    loop {
        let accepted = tokio::select! {
            () = stopped(&mut stopping) => return,
            accepted = listener.accept() => accepted,
        };
        let (stream, peer) = match accepted {
            Ok(accepted) => accepted,
            Err(error) => {
                // Out of file descriptors: pause briefly instead of spinning.
                app.log.error(app.clock.now(), None, &error.to_string());
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            }
        };
        // Anyone who is not a declared proxy is dropped without an answer.
        if only_proxies && !trusted.contains(&peer.ip().to_canonical()) {
            continue;
        }
        let Ok(permit) = open.clone().try_acquire_owned() else {
            continue;
        };
        let (app, router, tls) = (app.clone(), router.clone(), tls.clone());
        tokio::spawn(async move {
            let _permit = permit;
            let _ = stream.set_nodelay(true);
            match tls {
                None => serve(app, stream, router, peer).await,
                // The handshake runs in its own task with a deadline, or one slow machine would
                // block all those after it.
                Some(tls) => {
                    if let Some(stream) = handshake(&tls, stream).await {
                        serve(app, stream, router, peer).await;
                    }
                }
            }
        });
    }
}

/// Waits until the server is told to stop. Does not hold the channel's read lock across an `await`.
async fn stopped(stopping: &mut watch::Receiver<bool>) {
    let _ = stopping.wait_for(|stop| *stop).await;
}

async fn handshake(tls: &Tls, stream: TcpStream) -> Option<SslStream<TcpStream>> {
    let ssl = Ssl::new(tls.acceptor().context()).ok()?;
    let mut stream = SslStream::new(ssl, stream).ok()?;
    let done = tokio::time::timeout(HANDSHAKE, Pin::new(&mut stream).accept()).await;
    matches!(done, Ok(Ok(()))).then_some(stream)
}

async fn serve<S>(app: Arc<App>, stream: S, router: Router, peer: SocketAddr)
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let service = service_fn(move |request: hyper::Request<Incoming>| {
        let mut request = request.map(Body::new);
        request.extensions_mut().insert(Peer(peer));
        router.clone().oneshot(request)
    });
    let connection = http1::Builder::new()
        .timer(TokioTimer::new())
        .header_read_timeout(HEADERS)
        .serve_connection(TokioIo::new(stream), service);
    let mut connection = std::pin::pin!(connection);
    let mut stopping = app.changes.stopping();
    tokio::select! {
        _ = connection.as_mut() => {}
        () = stopped(&mut stopping) => {
            connection.as_mut().graceful_shutdown();
            let _ = tokio::time::timeout(LAST_CALLS, connection).await;
        }
    }
}
