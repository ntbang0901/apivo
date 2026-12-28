use s1post_core::WireUrl;

pub const NOW: i64 = 1_800_000_000;

/// Reads `scheme://host/path`. Tests only use simple URLs, without a port or query.
pub fn url(text: &str) -> WireUrl {
    let (scheme, rest) = text.split_once("://").expect("scheme is missing");
    let (host, path) = match rest.find('/') {
        Some(at) => (&rest[..at], &rest[at..]),
        None => (rest, "/"),
    };
    WireUrl {
        scheme: scheme.into(),
        username: None,
        password: None,
        host: host.trim_matches(['[', ']']).into(),
        port: None,
        path: path.into(),
        query: None,
        fragment: None,
    }
}
