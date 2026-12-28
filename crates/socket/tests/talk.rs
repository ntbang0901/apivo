use std::time::Duration;

use bytes::Bytes;
use s1post_socket::{ClosedBy, Gone, Handle, Handshake, Notice, Refused, run, stream};
use s1post_testkit::socket::SocketServer;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt, DuplexStream, duplex},
    net::TcpStream,
    sync::mpsc::Receiver,
};

async fn open(server: &SocketServer, path: &str, max: usize) -> (Handle, Receiver<Notice>) {
    let handshake = Handshake::new(vec![]);
    let mut io = TcpStream::connect(server.address()).await.unwrap();
    let mut head = format!("GET {path} HTTP/1.1\r\nHost: {}\r\n", server.address());
    for (name, value) in handshake.headers() {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    io.write_all(format!("{head}\r\n").as_bytes())
        .await
        .unwrap();
    // Read byte by byte, so frames right after the answer stay intact.
    let mut answer = vec![];
    while !answer.ends_with(b"\r\n\r\n") {
        answer.push(io.read_u8().await.unwrap());
    }
    run(stream(io, max).await)
}

async fn next(notices: &mut Receiver<Notice>) -> Notice {
    let wait = tokio::time::timeout(Duration::from_secs(10), notices.recv());
    wait.await
        .expect("a message must arrive")
        .expect("the channel is still open")
}

fn message(binary: bool, data: impl Into<Bytes>) -> Notice {
    Notice::Message {
        binary,
        data: data.into(),
    }
}

#[tokio::test]
async fn messages_go_both_ways_and_closing_keeps_the_code_and_reason() {
    let server = SocketServer::start();
    let (handle, mut notices) = open(&server, "/echo", 0).await;
    handle.text("Chào 👋".into()).await.unwrap();
    assert_eq!(next(&mut notices).await, message(false, "Chào 👋"));
    handle.binary(Bytes::from_static(&[0, 255])).await.unwrap();
    assert_eq!(next(&mut notices).await, message(true, &[0, 255][..]));
    handle.ping(Bytes::from_static(b"p1")).await.unwrap();
    assert_eq!(next(&mut notices).await, Notice::Pong("p1".into()));
    handle.close(4321, "đủ rồi".into()).await.unwrap();
    let closed = Notice::Closed {
        code: Some(4321),
        reason: "đủ rồi".into(),
        by: ClosedBy::App,
    };
    assert_eq!(next(&mut notices).await, closed);
    assert_eq!(notices.recv().await, None);
    assert!(handle.text("muộn".into()).await.is_err());
}

#[tokio::test]
async fn a_server_ping_is_answered_and_a_server_close_is_told() {
    let server = SocketServer::start();
    let (_handle, mut notices) = open(&server, "/ping", 0).await;
    assert_eq!(next(&mut notices).await, Notice::Ping("còn đó".into()));
    let thanks = message(false, "đã nhận pong còn đó");
    assert_eq!(next(&mut notices).await, thanks);

    let (_handle, mut notices) = open(&server, "/close?code=4000&reason=bye", 0).await;
    let closed = Notice::Closed {
        code: Some(4000),
        reason: "bye".into(),
        by: ClosedBy::Server,
    };
    assert_eq!(next(&mut notices).await, closed);
}

#[tokio::test]
async fn a_dropped_connection_and_a_message_too_big_say_why() {
    let server = SocketServer::start();
    let (_handle, mut notices) = open(&server, "/cut", 0).await;
    assert_eq!(next(&mut notices).await, message(false, "một"));
    let Notice::Lost(why) = next(&mut notices).await else {
        panic!("a drop must be reported");
    };
    assert!(why.contains("gave no reason"), "{why}");

    let (_handle, mut notices) = open(&server, "/flood?n=1&size=200", 100).await;
    let too_big = Notice::TooBig {
        size: 200,
        max: 100,
    };
    assert_eq!(next(&mut notices).await, too_big);

    let (_handle, mut notices) = open(&server, "/broken", 0).await;
    let Notice::Broken(why) = next(&mut notices).await else {
        panic!("an invalid frame must be reported");
    };
    assert!(why.contains("UTF-8"), "{why}");

    // The server learns why the app dropped the connection: message too large, broken text.
    for _ in 0..500 {
        if server.closes().len() == 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(server.closes(), [1009, 1007]);
}

#[tokio::test]
async fn a_slow_reader_loses_nothing() {
    let server = SocketServer::start();
    let (handle, mut notices) = open(&server, "/flood?n=5000&size=100", 0).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    // Sending still works with a full queue.
    handle.text("vẫn gửi được".into()).await.unwrap();
    let mut count = 0;
    loop {
        match next(&mut notices).await {
            Notice::Message { data, .. } if data.len() == 100 => count += 1,
            Notice::Message { data, .. } => {
                assert_eq!(data, "vẫn gửi được");
                break;
            }
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(count, 5000);
}

fn closed(code: u16, reason: &str, by: ClosedBy) -> Notice {
    Notice::Closed {
        code: Some(code),
        reason: reason.into(),
        by,
    }
}

/// An in-memory connection, so the other end can behave in ways real servers rarely do.
async fn wired() -> (Handle, Receiver<Notice>, DuplexStream) {
    let (ours, theirs) = duplex(1024);
    let (handle, notices) = run(stream(ours, 0).await);
    (handle, notices, theirs)
}

#[tokio::test]
async fn a_server_that_says_goodbye_but_keeps_the_connection_is_not_waited_for_forever() {
    let (_handle, mut notices, mut server) = wired().await;
    server
        .write_all(&[0x88, 5, 0x03, 0xe8, b'b', b'y', b'e'])
        .await
        .unwrap();
    assert_eq!(
        next(&mut notices).await,
        closed(1000, "bye", ClosedBy::Server)
    );
    let mut answer = [0; 2];
    server.read_exact(&mut answer).await.unwrap();
    assert_eq!(answer[0], 0x88);
}

#[tokio::test]
async fn closing_ends_even_when_the_server_stopped_reading() {
    let (handle, mut notices, _server) = wired().await;
    handle.text("x".repeat(100_000)).await.unwrap();
    handle.close(1000, "thôi".into()).await.unwrap();
    assert!(handle.text("muộn".into()).await.is_err());
    assert_eq!(handle.close(1000, String::new()).await, Err(Gone.into()));
    assert_eq!(
        next(&mut notices).await,
        closed(1000, "thôi", ClosedBy::App)
    );
    assert_eq!(notices.recv().await, None);
}

#[tokio::test]
async fn control_frames_the_standard_forbids_are_not_sent() {
    let server = SocketServer::start();
    let (handle, mut notices) = open(&server, "/echo", 0).await;
    let long = Bytes::from(vec![b'x'; 126]);
    assert_eq!(handle.ping(long).await, Err(Refused::PingTooLong(126)));
    for code in [0, 999, 1005, 1006, 1015, 2000, 5000] {
        let refused = handle.close(code, String::new()).await;
        assert_eq!(refused, Err(Refused::Code(code)));
    }
    let long = "ộ".repeat(42);
    let refused = handle.close(1000, long).await;
    assert_eq!(refused, Err(Refused::ReasonTooLong(126)));
    // A refusal leaves the connection intact.
    handle.text("vẫn nối".into()).await.unwrap();
    assert_eq!(next(&mut notices).await, message(false, "vẫn nối"));
}

#[tokio::test]
async fn cutting_stops_without_waiting_for_the_server() {
    let server = SocketServer::start();
    let (handle, mut notices) = open(&server, "/echo", 0).await;
    handle.cut();
    let closed = Notice::Closed {
        code: None,
        reason: String::new(),
        by: ClosedBy::App,
    };
    assert_eq!(next(&mut notices).await, closed);
    assert_eq!(notices.recv().await, None);
}
