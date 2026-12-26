use std::{
    io::{Read, Write},
    net::TcpStream,
};

use s1post_testkit::{Reply, Server};
use serde_json::json;

fn talk(server: &Server, message: &str) -> String {
    let mut stream = TcpStream::connect(server.host()).unwrap();
    stream.write_all(message.as_bytes()).unwrap();
    stream.shutdown(std::net::Shutdown::Write).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer
}

#[test]
fn records_header_names_order_and_body() {
    let server = Server::start();
    let answer = talk(
        &server,
        "POST /x?a=1 HTTP/1.1\r\nhOsT: y\r\nB: 2\r\nb: 3\r\nContent-Length: 3\r\n\r\nabc",
    );
    assert!(answer.starts_with("HTTP/1.1 200 OK\r\n"), "{answer}");
    let request = &server.requests()[0];
    assert_eq!(request.line, "POST /x?a=1 HTTP/1.1");
    let names: Vec<_> = request
        .headers
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(names, ["hOsT", "B", "b", "Content-Length"]);
    assert_eq!(request.text(), "abc");
}

#[test]
fn reads_chunked_body_and_keeps_the_connection() {
    let server = Server::start();
    talk(
        &server,
        "POST /a HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n2\r\nde\r\n0\r\n\r\nGET /b HTTP/1.1\r\n\r\n",
    );
    assert_eq!(server.requests()[0].text(), "abcde");
    assert_eq!(server.trail(), "/a /b");
    talk(&server, "GET /c HTTP/1.1\r\n\r\n");
    let connections: Vec<_> = server.requests().iter().map(|r| r.connection).collect();
    assert_eq!(connections, [0, 0, 1]);
}

#[test]
fn replies_in_turn_then_repeats_the_last() {
    let server =
        Server::with_replies(&json!({"/a": [{"status": 500}, {"status": 201, "body": "x"}]}));
    let get = "GET /a HTTP/1.1\r\n\r\n";
    let answer = talk(&server, &get.repeat(3));
    let codes: Vec<_> = answer
        .lines()
        .filter_map(|line| line.split("HTTP/1.1 ").nth(1))
        .map(|rest| &rest[..3])
        .collect();
    assert_eq!(codes, ["500", "201", "201"]);
}

#[test]
fn head_gets_the_length_without_the_body() {
    let server = Server::start();
    server.reply("/a", Reply::text("hello"));
    let answer = talk(&server, "HEAD /a HTTP/1.1\r\n\r\n");
    assert!(answer.ends_with("Content-Length: 5\r\n\r\n"), "{answer}");
}

#[test]
fn base_in_a_reply_is_the_address_of_this_server() {
    let server = Server::with_replies(&json!({
        "/a": {"status": 302, "headers": [["Location", "__BASE__/b"]], "body": {"next": "__BASE__/c"}},
    }));
    let answer = talk(&server, "GET /a HTTP/1.1\r\n\r\n");
    let location = format!("Location: {}\r\n", server.url("/b"));
    assert!(answer.contains(&location), "{answer}");
    let body = format!(r#"{{"next":"{}"}}"#, server.url("/c"));
    assert!(answer.ends_with(&body), "{answer}");
}

#[test]
fn bytes_left_after_the_last_request_are_not_a_request() {
    let server = Server::start();
    talk(&server, "POST /a HTTP/1.1\r\n\r\nx=1");
    assert_eq!(server.trail(), "/a");
}

#[test]
fn a_content_length_that_is_not_a_number_means_no_body() {
    let server = Server::start();
    talk(
        &server,
        "POST /a HTTP/1.1\r\nContent-Length: abc\r\n\r\nGET /b HTTP/1.1\r\n\r\n",
    );
    assert_eq!(server.trail(), "/a /b");
}
