//! A TCP link between app and server that cuts after exactly the given bytes.

use std::{
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::watch,
};

#[derive(Clone, Copy)]
pub enum Way {
    /// From app to server.
    Up,
    /// From server to app.
    Down,
}

/// Bytes still allowed each way; `usize::MAX` means no cut.
#[derive(Clone)]
struct Budget {
    left: Arc<[AtomicUsize; 2]>,
    cuts: Arc<AtomicUsize>,
    held: watch::Receiver<bool>,
}

pub struct CuttingProxy {
    pub address: SocketAddr,
    budget: Budget,
    hold: watch::Sender<bool>,
}

impl CuttingProxy {
    pub async fn start(server: SocketAddr) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (hold, held) = watch::channel(false);
        let budget = Budget {
            left: Arc::new([usize::MAX.into(), usize::MAX.into()]),
            cuts: Arc::default(),
            held,
        };
        let shared = budget.clone();
        tokio::spawn(async move {
            while let Ok((app, _)) = listener.accept().await {
                let budget = shared.clone();
                tokio::spawn(async move {
                    let Ok(server) = TcpStream::connect(server).await else {
                        return;
                    };
                    let (app_in, app_out) = app.into_split();
                    let (server_in, server_out) = server.into_split();
                    // Cutting one direction drops the whole connection.
                    tokio::select! {
                        () = carry(app_in, server_out, Way::Up, budget.clone()) => {}
                        () = carry(server_in, app_out, Way::Down, budget) => {}
                    }
                });
            }
        });
        Self {
            address,
            budget,
            hold,
        }
    }

    /// Direction `way` passes only `bytes` more bytes, over all connections.
    pub fn cut_after(&self, way: Way, bytes: usize) {
        self.budget.left[way as usize].store(bytes, Ordering::SeqCst);
    }

    /// Holds server answers on the way until released.
    pub fn hold_answers(&self, held: bool) {
        self.hold.send_replace(held);
    }

    pub fn heal(&self) {
        for left in self.budget.left.iter() {
            left.store(usize::MAX, Ordering::SeqCst);
        }
    }

    /// Connections cut.
    pub fn cuts(&self) -> usize {
        self.budget.cuts.load(Ordering::SeqCst)
    }
}

async fn carry(
    mut from: impl AsyncReadExt + Unpin,
    mut to: impl AsyncWriteExt + Unpin,
    way: Way,
    mut budget: Budget,
) {
    let mut buffer = [0; 512];
    loop {
        let Ok(read @ 1..) = from.read(&mut buffer).await else {
            return;
        };
        if matches!(way, Way::Down) && budget.held.wait_for(|held| !held).await.is_err() {
            return;
        }
        let left = &budget.left[way as usize];
        let before = left
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |left| {
                Some(match left {
                    usize::MAX => left,
                    left => left.saturating_sub(read),
                })
            })
            .unwrap_or_default();
        let pass = read.min(before);
        if to.write_all(&buffer[..pass]).await.is_err() {
            return;
        }
        if pass < read {
            budget.cuts.fetch_add(1, Ordering::SeqCst);
            return;
        }
    }
}
