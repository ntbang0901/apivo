use s1post_core::WireUrl;

pub const NOW: i64 = 1_800_000_000;

/// Đọc `scheme://host/path`. Test chỉ dùng URL đơn giản, không có cổng hay query.
pub fn url(text: &str) -> WireUrl {
    let (scheme, rest) = text.split_once("://").expect("thiếu scheme");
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
