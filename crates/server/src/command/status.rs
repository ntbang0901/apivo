//! `status` and `doctor`: both read the data folder beside a running server and take no lock.

use std::{
    io::{Read, Write},
    net::TcpStream,
    path::Path,
    time::Duration,
};

use apivo_wire::ServerStatus;
use openssl::ssl::{SslConnector, SslMethod, SslVerifyMode};

use super::{is_set_up, say, typed};
use crate::{
    clock::{Clock, DAY, HOUR, utc},
    config::Config,
    door::error::Trouble,
    ops::{
        disk::Disk,
        heartbeat::Heartbeat,
        status::{Look, facts, gather, reaches},
    },
};

const PATIENCE: Duration = Duration::from_secs(10);

fn require(data: &Path) -> Result<Config, Trouble> {
    if !is_set_up(data)? {
        return Err(Trouble::conflict(
            "there is no server in the data folder yet",
        ));
    }
    Config::load(data)
}

pub async fn status(data: &Path, json: bool) -> Result<String, Trouble> {
    let config = require(data)?;
    let shown_for = data.to_owned();
    let data = data.to_owned();
    let found = blocking(move || {
        let now = Clock::default().now();
        let look = Look {
            checked: None,
            data: &data,
            config: &config,
            now,
            disk: &Disk::default(),
            beat: Heartbeat::read(&data, now),
        };
        let facts = facts(&look)?;
        Ok((gather(&look, &facts)?, now))
    })
    .await?;
    let (status, now) = found;
    match json {
        true => Ok(serde_json::to_string(&status)?),
        false => Ok(shown(&status, now, &typed(&shown_for, "doctor"))),
    }
}

fn shown(status: &ServerStatus, now: i64, doctor: &str) -> String {
    let running = match status.running_for {
        Some(age) => format!("running for {}", span(age)),
        None => "not running".to_owned(),
    };
    let size = |bytes: i64| match bytes {
        bytes if bytes >= 1 << 30 => format!("{:.1} GB", bytes as f64 / f64::from(1 << 30)),
        bytes => format!("{} MB", bytes >> 20),
    };
    let mut text = format!(
        "apivo-server {}, {running}\nAddress: {}\nPeople: {}\nWorkspaces: {}\nData: {}",
        status.version,
        status.address,
        status.people,
        status.workspaces,
        size(status.data_bytes),
    );
    if let Some(free) = status.disk_free {
        text += &format!("\nFree disk: {}", size(free));
    }
    if let Some(memory) = status.memory {
        text += &format!("\nMemory: {}", size(memory));
    }
    text += &match status.backups.files.first() {
        Some(last) => format!("\nLast backup: {} ({} ago)", last.name, span(now - last.at)),
        None => "\nLast backup: none".into(),
    };
    if let Some(error) = status.errors.first() {
        text += &format!("\nLast error: {} {}", utc(error.at), error.message);
    }
    let wrong = status.checks.iter().filter(|one| !one.ok).count();
    if wrong > 0 {
        text += &format!("\n{}: {doctor}", attention(wrong));
    }
    text
}

fn span(millis: i64) -> String {
    let (count, unit) = match millis.max(0) {
        millis if millis >= 2 * DAY => (millis / DAY, "days"),
        millis if millis >= 2 * HOUR => (millis / HOUR, "hours"),
        millis => (millis / 60_000, "minutes"),
    };
    format!("{count} {unit}")
}

pub async fn doctor(data: &Path, json: bool, time_from: Option<String>) -> Result<String, Trouble> {
    let config = require(data)?;
    let data = data.to_owned();
    let found = blocking(move || {
        let now = Clock::default().now();
        let beat = Heartbeat::read(&data, now);
        let running = beat.is_some();
        let look = Look {
            checked: None,
            data: &data,
            config: &config,
            now,
            disk: &Disk::default(),
            beat,
        };
        let mut facts = facts(&look)?;
        // With no server running, nothing is expected to answer.
        facts.reachable = running.then(|| reaches(&config.address()));
        facts.skew = time_from.as_deref().map(skew).transpose()?;
        Ok(crate::ops::doctor::checks(&facts))
    })
    .await?;
    let wrong = found.iter().filter(|one| !one.ok).count();
    let text = match json {
        true => serde_json::to_string(&found)?,
        false => found
            .iter()
            .map(|one| match &one.fix {
                Some(fix) => format!("[!!] {}\n     To fix: {fix}", one.message),
                None => format!("[ok] {}", one.message),
            })
            .collect::<Vec<_>>()
            .join("\n"),
    };
    if wrong == 0 {
        return Ok(text);
    }
    say(&text);
    Err(Trouble::conflict(&attention(wrong)))
}

fn attention(wrong: usize) -> String {
    match wrong {
        1 => "1 check needs attention".into(),
        _ => format!("{wrong} checks need attention"),
    }
}

/// Seconds this machine's clock is ahead of the `Date` header of `address`. Only asked when the
/// owner names an address: the server calls nobody by itself.
fn skew(address: &str) -> Result<i64, Trouble> {
    let wrong =
        |what: String| Trouble::invalid(format!("could not read the time from {address}: {what}"));
    let url = url::Url::parse(address).map_err(|error| wrong(error.to_string()))?;
    let host = url.host_str().ok_or_else(|| wrong("no host".into()))?;
    let port = url.port_or_known_default().unwrap_or(443);
    let stream = TcpStream::connect((host, port)).map_err(|error| wrong(error.to_string()))?;
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    let request = format!("HEAD / HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n");
    let head = match url.scheme() {
        "http" => head(stream, &request),
        "https" => {
            // Nothing is sent but this line, and a false answer only misleads this one check; the
            // container holds no certificate authorities to check against.
            let mut connector = SslConnector::builder(SslMethod::tls())?;
            connector.set_verify(SslVerifyMode::NONE);
            let stream = connector
                .build()
                .connect(host, stream)
                .map_err(|error| wrong(error.to_string()))?;
            head(stream, &request)
        }
        other => return Err(wrong(format!("{other} is not http or https"))),
    }
    .map_err(|error| wrong(error.to_string()))?;
    let theirs = date(&head).ok_or_else(|| wrong("it sent no date".into()))?;
    Ok(Clock::default().now() / 1000 - theirs)
}

fn head(mut stream: impl Read + Write, request: &str) -> std::io::Result<String> {
    stream.write_all(request.as_bytes())?;
    let mut found = vec![];
    let mut piece = [0; 1024];
    while found.len() < 16 * 1024 && !found.windows(4).any(|end| end == b"\r\n\r\n") {
        let read = stream.read(&mut piece)?;
        if read == 0 {
            break;
        }
        found.extend_from_slice(piece.get(..read).unwrap_or_default());
    }
    Ok(String::from_utf8_lossy(&found).into_owned())
}

/// Seconds since 1970 of the `Date` header.
fn date(head: &str) -> Option<i64> {
    let value = head.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.eq_ignore_ascii_case("date").then(|| value.trim())
    })?;
    let parsed = jiff::fmt::rfc2822::parse(value).ok()?;
    Some(parsed.timestamp().as_second())
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Trouble> + Send + 'static,
) -> Result<T, Trouble> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| Trouble::Internal(error.to_string()))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_date_of_an_answer_is_read() {
        let head = "HTTP/1.1 200 OK\r\ndate: Wed, 30 Dec 2026 12:00:00 GMT\r\n\r\n";
        assert_eq!(date(head), Some(1_798_632_000));
        assert_eq!(date("HTTP/1.1 200 OK\r\n\r\n"), None);
    }
}
