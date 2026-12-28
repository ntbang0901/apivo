//! Shorthand `Authorization`: HTTP Client and REST Client encode the name and password, and sign AWS, when sending.

use s1post_store::AuthDoc;

use crate::foreign;

/// `None` when the value can already be sent as is.
pub(super) fn read(value: &str) -> Option<AuthDoc> {
    let (scheme, rest) = value.trim().split_once(char::is_whitespace)?;
    let words = words(rest);
    match (scheme.to_ascii_lowercase().as_str(), &words[..]) {
        (kind @ ("basic" | "digest"), [_, _, ..]) => {
            let (username, password) = (words[0], &words[1..]);
            Some(login(kind, username, &password.join(" ")))
        }
        (kind @ ("basic" | "digest"), [only]) => {
            let colon = split_outside(only, |c| c == ':').next()?.len();
            (colon < only.len()).then(|| login(kind, &only[..colon], &only[colon + 1..]))
        }
        ("aws", [access, secret, more @ ..]) => {
            let named = |name: &str| {
                let found = more.iter().find_map(|word| word.strip_prefix(name));
                found.unwrap_or_default().to_owned()
            };
            Some(foreign::auth(
                "awsv4",
                [
                    ("accessKey", (*access).to_owned()),
                    ("secretKey", (*secret).to_owned()),
                    ("sessionToken", named("token:")),
                    ("region", named("region:")),
                    ("service", named("service:")),
                ],
            ))
        }
        _ => None,
    }
}

fn login(kind: &str, username: &str, password: &str) -> AuthDoc {
    let params = [
        ("username", username.to_owned()),
        ("password", password.to_owned()),
    ];
    foreign::auth(kind, params)
}

fn words(text: &str) -> Vec<&str> {
    split_outside(text, char::is_whitespace)
        .filter(|word| !word.is_empty())
        .collect()
}

/// Split at `is_cut` characters outside `{{ }}`, since `{{ name }}` may contain spaces.
fn split_outside(text: &str, is_cut: impl Fn(char) -> bool) -> impl Iterator<Item = &str> {
    let mut depth = 0_usize;
    text.split(move |c: char| {
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        depth == 0 && is_cut(c)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(value: &str) -> Option<String> {
        let auth = read(value)?;
        let params: Vec<String> = auth
            .params
            .iter()
            .map(|(name, value)| format!("{name}={}", value.as_str().unwrap_or_default()))
            .collect();
        Some(format!("{} {}", auth.kind, params.join(",")))
    }

    #[test]
    fn a_login_written_plainly_becomes_authentication() {
        for value in ["Basic lan mk", "basic lan:mk"] {
            assert_eq!(
                params(value).as_deref(),
                Some("basic username=lan,password=mk")
            );
        }
        assert_eq!(
            params("Basic lan mk có cách").as_deref(),
            Some("basic username=lan,password=mk có cách")
        );
        assert_eq!(
            params("Digest {{ tên }}:{{ mật khẩu }}").as_deref(),
            Some("digest username={{ tên }},password={{ mật khẩu }}")
        );
        assert_eq!(
            params("AWS AK SK token:T region:ap-1 service:s3").as_deref(),
            Some("awsv4 accessKey=AK,secretKey=SK,sessionToken=T,region=ap-1,service=s3")
        );
    }

    #[test]
    fn a_value_that_is_sent_as_written_stays_a_header() {
        for value in [
            "Basic bGFuOm1r",
            "Basic {{credentials}}",
            "Bearer a b",
            "AWS4-HMAC-SHA256 Credential=a, SignedHeaders=b",
            "Basic",
            "",
        ] {
            assert_eq!(params(value), None, "{value}");
        }
    }
}
