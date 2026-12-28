//! The opening handshake of RFC 6455: the headers that ask to switch protocols, and how to check the answer.

use base64::{Engine, engine::general_purpose::STANDARD};
use openssl::{rand::rand_bytes, sha::sha1};

/// The fixed string RFC 6455 requires the server to append to the key before hashing.
const GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum HandshakeError {
    #[error("the server returned {0} instead of 101, so the WebSocket did not open")]
    Status(u16),
    #[error("the server returned 101 without the Upgrade: websocket header")]
    Upgrade,
    #[error("the server returned 101 without the Connection: Upgrade header")]
    Connection,
    #[error(
        "the response is not from a WebSocket server (Sec-WebSocket-Accept does not match), \
         usually because of a proxy in between"
    )]
    Accept,
    #[error("the server picked the subprotocol {0}, which was not requested")]
    Protocol(String),
    #[error("the server turned on the extension {0}, which is not supported")]
    Extension(String),
}

/// One handshake, with its own key.
pub struct Handshake {
    key: String,
    protocols: Vec<String>,
}

impl Handshake {
    /// An empty `protocols` asks for no subprotocol.
    pub fn new(protocols: Vec<String>) -> Self {
        let mut nonce = [0; 16];
        // OpenSSL's generator only fails when the operating system gives no random numbers. This key holds
        // no secret, it only stops a proxy from replaying an old answer.
        let _ = rand_bytes(&mut nonce);
        Self {
            key: STANDARD.encode(nonce),
            protocols,
        }
    }

    /// The headers added when asking to switch protocols.
    pub fn headers(&self) -> Vec<(String, String)> {
        let mut headers = vec![
            ("Connection", "Upgrade".to_owned()),
            ("Upgrade", "websocket".to_owned()),
            ("Sec-WebSocket-Key", self.key.clone()),
            ("Sec-WebSocket-Version", "13".to_owned()),
        ];
        if !self.protocols.is_empty() {
            headers.push(("Sec-WebSocket-Protocol", self.protocols.join(", ")));
        }
        let owned = |(name, value): (&str, String)| (name.to_owned(), value);
        headers.into_iter().map(owned).collect()
    }

    /// Whether the server's answer really switched to WebSocket. Returns the subprotocol it picked.
    pub fn check<'a>(
        &self,
        status: u16,
        headers: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Result<Option<String>, HandshakeError> {
        if status != 101 {
            return Err(HandshakeError::Status(status));
        }
        let (mut upgrade, mut connection, mut accept, mut protocol) = (false, false, None, None);
        for (name, value) in headers {
            let value = value.trim();
            let listed = |wanted: &str| {
                value
                    .split(',')
                    .any(|part| part.trim().eq_ignore_ascii_case(wanted))
            };
            match name.to_ascii_lowercase().as_str() {
                "upgrade" => upgrade |= listed("websocket"),
                "connection" => connection |= listed("upgrade"),
                "sec-websocket-accept" => accept = Some(value),
                "sec-websocket-protocol" => protocol = Some(value.to_owned()),
                "sec-websocket-extensions" if !value.is_empty() => {
                    return Err(HandshakeError::Extension(value.to_owned()));
                }
                _ => {}
            }
        }
        if !upgrade {
            return Err(HandshakeError::Upgrade);
        }
        if !connection {
            return Err(HandshakeError::Connection);
        }
        let expected = STANDARD.encode(sha1(format!("{}{GUID}", self.key).as_bytes()));
        if accept != Some(expected.as_str()) {
            return Err(HandshakeError::Accept);
        }
        // Picked without being asked: it answers a header the user typed.
        if let Some(chosen) = &protocol
            && !self.protocols.is_empty()
            && !self.protocols.contains(chosen)
        {
            return Err(HandshakeError::Protocol(chosen.clone()));
        }
        Ok(protocol)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(extra: &[(&str, &str)]) -> Vec<(String, String)> {
        let mut headers = vec![
            ("upgrade", "WebSocket"),
            ("connection", "keep-alive, Upgrade"),
            ("sec-websocket-accept", "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="),
        ];
        headers.retain(|(name, _)| !extra.iter().any(|(other, _)| other == name));
        headers.extend_from_slice(extra);
        headers
            .iter()
            .filter(|(_, value)| !value.is_empty())
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect()
    }

    fn check(handshake: &Handshake, status: u16, headers: &[(String, String)]) -> String {
        let headers = headers.iter().map(|(n, v)| (n.as_str(), v.as_str()));
        match handshake.check(status, headers) {
            Ok(protocol) => protocol.unwrap_or_default(),
            Err(error) => error.to_string(),
        }
    }

    #[test]
    fn only_a_proper_switch_is_accepted() {
        // The sample key and answer from RFC 6455.
        let handshake = Handshake {
            key: "dGhlIHNhbXBsZSBub25jZQ==".into(),
            protocols: vec!["gia.v2".into()],
        };
        assert_eq!(check(&handshake, 101, &answer(&[])), "");
        let chosen = answer(&[("sec-websocket-protocol", "gia.v2")]);
        assert_eq!(check(&handshake, 101, &chosen), "gia.v2");
        for (extra, said) in [
            (("upgrade", ""), "Upgrade: websocket"),
            (("connection", "close"), "Connection: Upgrade"),
            (("sec-websocket-accept", "sai"), "Sec-WebSocket-Accept"),
            (("sec-websocket-protocol", "khac"), "khac"),
            (
                ("sec-websocket-extensions", "permessage-deflate"),
                "permessage-deflate",
            ),
        ] {
            let why = check(&handshake, 101, &answer(&[extra]));
            assert!(why.contains(said), "{extra:?}: {why}");
        }
        let why = check(&handshake, 200, &answer(&[]));
        assert!(why.contains("200"), "{why}");
    }

    #[test]
    fn each_handshake_has_its_own_key_and_asks_for_the_protocols() {
        let first = Handshake::new(vec!["a".into(), "b".into()]).headers();
        let second = Handshake::new(vec![]).headers();
        let value = |headers: &[(String, String)], name: &str| {
            let found = headers.iter().find(|(n, _)| n == name);
            found.map(|(_, value)| value.clone())
        };
        assert_eq!(
            value(&first, "Sec-WebSocket-Protocol").as_deref(),
            Some("a, b")
        );
        assert_eq!(value(&second, "Sec-WebSocket-Protocol"), None);
        assert_eq!(
            value(&first, "Sec-WebSocket-Version").as_deref(),
            Some("13")
        );
        assert_eq!(value(&first, "Sec-WebSocket-Key").unwrap().len(), 24);
        assert_ne!(
            value(&first, "Sec-WebSocket-Key"),
            value(&second, "Sec-WebSocket-Key")
        );
    }
}
