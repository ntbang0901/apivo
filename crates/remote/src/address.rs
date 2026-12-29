//! A server address, typed by hand or pasted from an invite link.

use apivo_core::is_link_scheme;
use url::Url;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Server {
    pub address: Url,
    /// SHA-256 of the server's certificate. `None` means the operating system trusts the
    /// certificate.
    pub pin: Option<[u8; 32]>,
}

/// The address as the user types it. `https://` is added when missing; anything other than HTTPS is
/// refused.
pub fn address(text: &str) -> Option<Url> {
    let text = text.trim();
    let whole = if text.contains("://") {
        text.to_owned()
    } else {
        format!("https://{text}")
    };
    let url = Url::parse(&whole).ok()?;
    let is_plain = url.username().is_empty() && url.password().is_none();
    (url.scheme() == "https" && url.host_str().is_some() && is_plain).then_some(url)
}

/// `apivo://server?at=<address>&cert=sha256:<hex>`, handed out by the server's owner.
pub fn invite(text: &str) -> Option<Server> {
    let url = Url::parse(text.trim()).ok()?;
    if !is_link_scheme(url.scheme()) || url.host_str() != Some("server") {
        return None;
    }
    let find = |key: &str| {
        let mut pairs = url.query_pairs();
        pairs
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.into_owned())
    };
    let pin = match find("cert") {
        Some(cert) => Some(fingerprint(cert.strip_prefix("sha256:")?)?),
        None => None,
    };
    Some(Server {
        address: address(&find("at")?)?,
        pin,
    })
}

fn fingerprint(hex: &str) -> Option<[u8; 32]> {
    let digits: Vec<u8> = hex
        .chars()
        .filter(|c| *c != ':')
        .map(|c| c.to_digit(16).and_then(|d| u8::try_from(d).ok()))
        .collect::<Option<_>>()?;
    let bytes: Vec<u8> = digits
        .chunks(2)
        .map(|pair| pair.iter().fold(0, |all, d| all * 16 + d))
        .collect();
    (digits.len() == 64)
        .then(|| bytes.try_into().ok())
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_invite_carries_the_address_and_the_fingerprint() {
        let hex = "0a".repeat(32);
        let found = invite(&format!(
            " apivo://server?at=https://10.0.0.2:8443&cert=sha256:{hex} "
        ))
        .unwrap();
        assert_eq!(found.address.as_str(), "https://10.0.0.2:8443/");
        assert_eq!(found.pin, Some([10; 32]));
        assert_eq!(
            invite("apivo://server?at=https://a.test").unwrap().pin,
            None
        );
        for bad in [
            "apivo://server",
            "apivo://server?at=http://a.test",
            "apivo://server?at=https://a.test&cert=sha256:00",
            "apivo://server?at=https://a.test&cert=md5:00",
            "apivo://other?at=https://a.test",
            "https://a.test",
        ] {
            assert_eq!(invite(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_typed_address_gets_https_and_nothing_else_is_taken() {
        assert_eq!(
            address("team.example:8443").unwrap().as_str(),
            "https://team.example:8443/"
        );
        assert_eq!(address("http://team.example"), None);
        assert_eq!(address("https://an:x@team.example"), None);
        assert_eq!(address("  "), None);
    }
}
