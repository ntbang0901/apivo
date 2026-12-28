//! Stopping midway: what was received stays, and it is reported as stopped by the user.

mod common;

use std::{sync::Arc, time::Duration};

use common::*;
use s1post_http::{Halt, HttpError, Observer, Progress, SendOptions};

struct StopAtFirstChunk(Arc<Halt>);

impl Observer for StopAtFirstChunk {
    fn on_progress(&self, progress: Progress) {
        if matches!(progress, Progress::Chunk(_)) {
            self.0.stop();
        }
    }
}

#[tokio::test]
async fn stopping_keeps_what_has_arrived() {
    let server = server(|mut conn| async move {
        conn.more().await;
        conn.send("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4\r\nmot\n\r\n")
            .await;
        tokio::time::sleep(Duration::from_secs(60)).await;
    })
    .await;
    let halt = Arc::new(Halt::default());
    let options = SendOptions {
        halt: Some(halt.clone()),
        observer: Some(Arc::new(StopAtFirstChunk(halt.clone()))),
        ..options()
    };
    let error = client()
        .send(get(&server.url("/")), &options)
        .await
        .unwrap_err();
    assert!(
        matches!(error.error, HttpError::Stopped),
        "{:?}",
        error.error
    );
    let response = error.hops[0].response.as_ref().unwrap();
    assert_eq!(response.body.as_ref(), b"mot\n");
}

#[tokio::test]
async fn a_halt_pressed_before_sending_stops_at_once() {
    let server = server(|mut conn| async move {
        conn.more().await;
        tokio::time::sleep(Duration::from_secs(60)).await;
    })
    .await;
    let halt = Arc::new(Halt::default());
    halt.stop();
    let options = SendOptions {
        halt: Some(halt),
        ..options()
    };
    let error = client()
        .send(get(&server.url("/")), &options)
        .await
        .unwrap_err();
    assert!(matches!(error.error, HttpError::Stopped));
}
