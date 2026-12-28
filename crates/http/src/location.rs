//! Joins the `Location` header with the current URL (RFC 3986 section 5.2), encoding as Postman does.

use s1post_core::WireUrl;

use crate::{HttpError, pattern::split_port};

pub(crate) fn resolve(base: &WireUrl, location: &str) -> Result<WireUrl, HttpError> {
    let bad = |why: &str, code: &str| {
        let shown = without_login(location).escape_debug().to_string();
        let reason = format!("Location \"{shown}\" {why}");
        Err(HttpError::protocol(&reason, code))
    };
    let text = location.trim();
    let (text, fragment) = cut(text, '#');
    let (text, query) = cut(text, '?');
    // Browsers and Postman both treat \ in a path as /.
    let text = text.replace('\\', "/");

    let (scheme, rest) = match scheme_of(&text) {
        Some(len) => (Some(text[..len].to_ascii_lowercase()), &text[len + 1..]),
        None => (None, text.as_str()),
    };
    if let Some(scheme) = &scheme
        && !matches!(scheme.as_str(), "http" | "https")
    {
        return bad("points to an unsupported protocol", "ERR_INVALID_PROTOCOL");
    }

    let mut url = base.clone();
    url.query = query.map(|query| encode(query, IN_QUERY));
    url.fragment = fragment.map(|fragment| encode(fragment, IN_QUERY));
    match rest.strip_prefix("//") {
        Some(rest) => {
            let (authority, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
            url.scheme = scheme.unwrap_or(url.scheme);
            let (user, address) = match authority.rsplit_once('@') {
                Some((user, address)) => (Some(user), address),
                None => (None, authority),
            };
            (url.username, url.password) = match user.map(|u| u.split_once(':').unwrap_or((u, "")))
            {
                Some((name, password)) => (
                    Some(encode(name, IN_LOGIN)),
                    Some(encode(password, IN_LOGIN)),
                ),
                None => (None, None),
            };
            let (host, port) = split_port(address);
            url.port = match port {
                None | Some("") => None,
                Some(port) => match port.parse() {
                    Ok(port) => Some(port),
                    Err(_) => return bad("has an invalid port", "ERR_SOCKET_BAD_PORT"),
                },
            };
            if host.is_empty() {
                return bad("has no host name", "ERR_INVALID_URL");
            }
            url.host = match url::Host::parse(host) {
                Ok(url::Host::Ipv6(ip)) => ip.to_string(),
                Ok(host) => host.to_string(),
                Err(_) => return bad("has an invalid host name", "ENOTFOUND"),
            };
            url.path = if path.is_empty() {
                "/".into()
            } else {
                encode(path, IN_PATH)
            };
        }
        None if scheme.is_some() => return bad("has no host name", "ERR_INVALID_URL"),
        None if rest.is_empty() => {
            if query.is_none() {
                url.query = base.query.clone();
            }
        }
        None if rest.starts_with('/') => url.path = remove_dots(&encode(rest, IN_PATH)),
        None => {
            let folder = base.path.rfind('/').map_or("/", |at| &base.path[..=at]);
            url.path = remove_dots(&format!("{folder}{}", encode(rest, IN_PATH)));
        }
    }
    Ok(url)
}

/// Removes the `name:password@` part before it goes into an error message.
fn without_login(location: &str) -> String {
    let Some(start) = location.find("//").map(|at| at + 2) else {
        return location.to_owned();
    };
    let end = location[start..]
        .find(['/', '?', '#'])
        .map_or(location.len(), |at| start + at);
    match location[start..end].rfind('@') {
        Some(at) => format!("{}{}", &location[..start], &location[start + at + 1..]),
        None => location.to_owned(),
    }
}

fn cut(text: &str, at: char) -> (&str, Option<&str>) {
    match text.split_once(at) {
        Some((before, after)) => (before, Some(after)),
        None => (text, None),
    }
}

fn scheme_of(text: &str) -> Option<usize> {
    let len = text.find(':')?;
    let name = &text[..len];
    let valid = name.starts_with(|c: char| c.is_ascii_alphabetic())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b));
    valid.then_some(len)
}

/// Characters to encode in each position, besides spaces, control characters and non-ASCII. Taken
/// from Postman, because a server may compare the path byte for byte or verify a signature of the URL.
const IN_PATH: &[u8] = b"\"<>`{}";
const IN_QUERY: &[u8] = b"\"<>'";
const IN_LOGIN: &[u8] = b"\"'<>\\^`{|}";

/// Existing `%xx` and lone `%` are left as they are.
fn encode(text: &str, special: &[u8]) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte <= b' ' || byte >= 0x7f || special.contains(&byte) {
            out.push_str(&format!("%{byte:02X}"));
        } else {
            out.push(byte as char);
        }
    }
    out
}

fn remove_dots(path: &str) -> String {
    let mut out: Vec<&str> = vec![];
    let mut segments = path.split('/').skip(1).peekable();
    while let Some(segment) = segments.next() {
        let last = segments.peek().is_none();
        match segment {
            "." => {}
            ".." => drop(out.pop()),
            _ => {
                out.push(segment);
                continue;
            }
        }
        if last {
            out.push("");
        }
    }
    format!("/{}", out.join("/"))
}

pub(crate) fn percent_decode(text: &str) -> Vec<u8> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = |i: usize| bytes.get(i).and_then(|b| (*b as char).to_digit(16));
        if bytes[at] == b'%'
            && let (Some(high), Some(low)) = (hex(at + 1), hex(at + 2))
        {
            out.push((high * 16 + low) as u8);
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> WireUrl {
        WireUrl {
            scheme: "http".into(),
            username: None,
            password: None,
            host: "h.com".into(),
            port: Some(81),
            path: "/x/y/r".into(),
            query: Some("z=1".into()),
            fragment: Some("orig".into()),
        }
    }

    fn go(location: &str) -> String {
        resolve(&base(), location).map_or_else(|e| e.to_string(), |url| url.to_string())
    }

    /// The same as Postman except in two places. Postman reads headers as Latin-1, so non-ASCII text is
    /// encoded twice and goes to the wrong place. It also sends `./` and `../` as is; here they are
    /// resolved per RFC 3986.
    #[test]
    fn relative_and_absolute_forms() {
        for (location, expected) in [
            ("/t", "http://h.com:81/t"),
            ("t", "http://h.com:81/x/y/t"),
            ("../t", "http://h.com:81/x/t"),
            ("../../../../t", "http://h.com:81/t"),
            ("./", "http://h.com:81/x/y/"),
            ("..", "http://h.com:81/x/"),
            ("?q=1", "http://h.com:81/x/y/r?q=1"),
            ("#frag", "http://h.com:81/x/y/r?z=1#frag"),
            ("//other:82/t", "http://other:82/t"),
            ("https://Other.COM/a/../t", "https://other.com/a/../t"),
            ("HTTP://other", "http://other/"),
            ("http://other?x", "http://other/?x"),
            ("  /t  ", "http://h.com:81/t"),
            ("\\t", "http://h.com:81/t"),
            ("/\\t", "http://t/"),
            (
                "/a b\"<c>|{d}^`'/[e]",
                "http://h.com:81/a%20b%22%3Cc%3E|%7Bd%7D^%60'/[e]",
            ),
            ("/%zz/%C4%91", "http://h.com:81/%zz/%C4%91"),
            ("/t?a=b c&d=\\e", "http://h.com:81/t?a=b%20c&d=\\e"),
            ("/t?\"<'>|{d}^`", "http://h.com:81/t?%22%3C%27%3E|{d}^`"),
            ("/đ?x=é", "http://h.com:81/%C4%91?x=%C3%A9"),
            ("/t#a#b", "http://h.com:81/t#a#b"),
            ("/t;p=1?", "http://h.com:81/t;p=1?"),
            ("http://đường.vn/", "http://xn--ng-pma05d708i.vn/"),
            ("http://[::1]:8080/t", "http://[::1]:8080/t"),
            ("http://a:/t", "http://a/t"),
        ] {
            assert_eq!(go(location), expected, "{location}");
        }
    }

    #[test]
    fn hopeless_locations_are_errors() {
        for (location, code) in [
            ("http://", "ERR_INVALID_URL"),
            ("http:/t", "ERR_INVALID_URL"),
            ("http:t", "ERR_INVALID_URL"),
            ("http://[bad/t", "ENOTFOUND"),
            ("http://a b/", "ENOTFOUND"),
            ("http://a:99999/t", "ERR_SOCKET_BAD_PORT"),
            ("mailto:a@b", "ERR_INVALID_PROTOCOL"),
            ("ftp://h/t", "ERR_INVALID_PROTOCOL"),
            ("ws://h/t", "ERR_INVALID_PROTOCOL"),
            ("javascript:1", "ERR_INVALID_PROTOCOL"),
        ] {
            assert_eq!(
                resolve(&base(), location).unwrap_err().code(),
                code,
                "{location}"
            );
        }
        let error = resolve(&base(), "http://me:s3cret@h:x/a").unwrap_err();
        let error = error.to_string();
        assert!(
            error.contains("http://h:x/a") && !error.contains("s3cret"),
            "{error}"
        );
    }

    #[test]
    fn credentials_are_split_off_the_host() {
        let url = resolve(&base(), "http://me:p%40@o.com/").unwrap();
        assert_eq!(
            (url.username.as_deref(), url.password.as_deref()),
            (Some("me"), Some("p%40"))
        );
        assert_eq!(url.host, "o.com");
        assert_eq!(percent_decode("p%40%zz"), b"p@%zz");
    }
}
