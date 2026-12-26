use std::{
    io::{self, BufRead, BufReader, Read, Write},
    net::TcpStream,
    thread,
};

use serde_json::json;

use crate::{Recorded, Reply, State, lock, reply::reason};

pub(crate) fn serve(stream: &TcpStream, index: usize, state: &State) {
    let mut reader = BufReader::new(stream);
    while let Ok(Some(request)) = read_request(&mut reader, index) {
        lock(&state.requests).push(request.clone());
        let reply = choose(&request, state);
        thread::sleep(reply.delay);
        let sent = write_reply(stream, &request, &reply);
        if sent.is_err() || reply.close {
            return;
        }
    }
}

pub(crate) fn read_request(
    reader: &mut impl BufRead,
    connection: usize,
) -> io::Result<Option<Recorded>> {
    let Some(line) = read_line(reader)? else {
        return Ok(None);
    };
    let mut headers = vec![];
    loop {
        // Kết nối đóng giữa chừng thì phần đã đọc là rác còn thừa, không phải một request.
        let Some(line) = read_line(reader)? else {
            return Ok(None);
        };
        if line.is_empty() {
            break;
        }
        let (name, value) = line.split_once(':').unwrap_or((&line, ""));
        headers.push((name.to_owned(), value.trim().to_owned()));
    }
    let mut request = Recorded {
        connection,
        line,
        headers,
        body: vec![],
    };
    let chunked = request
        .header("transfer-encoding")
        .is_some_and(|value| value.to_ascii_lowercase().contains("chunked"));
    if chunked {
        while let Some(line) = read_line(reader)? {
            let size = usize::from_str_radix(line.trim(), 16).unwrap_or(0);
            read_exact(reader, size, &mut request.body)?;
            read_line(reader)?;
            if size == 0 {
                break;
            }
        }
    } else {
        let length = request
            .header("content-length")
            .and_then(|value| value.parse().ok())
            .unwrap_or(0);
        read_exact(reader, length, &mut request.body)?;
    }
    Ok(Some(request))
}

fn read_line(reader: &mut impl BufRead) -> io::Result<Option<String>> {
    let mut line = vec![];
    if reader.read_until(b'\n', &mut line)? == 0 {
        return Ok(None);
    }
    while line
        .last()
        .is_some_and(|byte| matches!(byte, b'\r' | b'\n'))
    {
        line.pop();
    }
    Ok(Some(String::from_utf8_lossy(&line).into_owned()))
}

fn read_exact(reader: &mut impl Read, size: usize, into: &mut Vec<u8>) -> io::Result<()> {
    let start = into.len();
    into.resize(start + size, 0);
    reader.read_exact(&mut into[start..])
}

/// Tìm theo cả query trước, rồi mới theo đường dẫn.
fn choose(request: &Recorded, state: &State) -> Reply {
    let target = request.target();
    let path = target.split('?').next().unwrap_or(target);
    let replies = lock(&state.replies);
    for key in [target, path] {
        if let Some(list) = replies.get(key) {
            let mut served = lock(&state.served);
            let turn = served.entry(key.to_owned()).or_default();
            let reply = list[(*turn).min(list.len() - 1)].clone();
            *turn += 1;
            return reply;
        }
    }
    let headers: Vec<_> = request.headers.iter().map(|(k, v)| json!([k, v])).collect();
    Reply::json(&json!({
        "method": request.method(),
        "target": target,
        "headers": headers,
        "body": request.text(),
    }))
}

fn write_reply(mut stream: &TcpStream, request: &Recorded, reply: &Reply) -> io::Result<()> {
    let phrase = reply.reason.as_deref().unwrap_or(reason(reply.status));
    let mut head = format!("HTTP/1.1 {} {phrase}\r\n", reply.status);
    for (name, value) in &reply.headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str(&format!("Content-Length: {}\r\n\r\n", reply.body.len()));
    let mut message = head.into_bytes();
    if request.method() != "HEAD" {
        message.extend_from_slice(&reply.body);
    }
    stream.write_all(&message)
}
