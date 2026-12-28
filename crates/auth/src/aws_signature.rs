//! The string to sign and signing key of AWS Signature Version 4.

use openssl::hash::MessageDigest;
use s1post_core::Request;

use crate::{
    AuthError,
    crypto::{hash, hex, hmac},
    query::{decode, segments, strict},
};

pub const ALGORITHM: &str = "AWS4-HMAC-SHA256";

pub struct Scope {
    pub secret_key: String,
    pub date_time: String,
    pub region: String,
    pub service: String,
}

pub fn names(headers: &[(String, String)]) -> String {
    let names: Vec<&str> = headers.iter().map(|(name, _)| name.as_str()).collect();
    names.join(";")
}

impl Scope {
    pub fn is_s3(&self) -> bool {
        self.service == "s3"
    }

    fn date(&self) -> &str {
        &self.date_time[..8]
    }

    pub fn path(&self) -> String {
        format!(
            "{}/{}/{}/aws4_request",
            self.date(),
            self.region,
            self.service
        )
    }

    pub fn signature(
        &self,
        request: &Request,
        headers: &[(String, String)],
        payload: &str,
    ) -> Result<String, AuthError> {
        let lines: String = headers.iter().map(|(n, v)| format!("{n}:{v}\n")).collect();
        let canonical = [
            &request.method.to_uppercase(),
            &self.canonical_path(&request.url.path),
            &self.canonical_query(request.url.query.as_deref().unwrap_or("")),
            &lines,
            &names(headers),
            payload,
        ]
        .join("\n");
        let sha256 = MessageDigest::sha256();
        let text = format!(
            "{ALGORITHM}\n{}\n{}\n{}",
            self.date_time,
            self.path(),
            hex(&hash(sha256, canonical.as_bytes())?),
        );
        let mut key = format!("AWS4{}", self.secret_key).into_bytes();
        for step in [self.date(), &self.region, &self.service, "aws4_request"] {
            key = hmac(sha256, &key, step.as_bytes())?;
        }
        Ok(hex(&hmac(sha256, &key, text.as_bytes())?))
    }

    /// S3 decodes the path and encodes it again, so `%2F` becomes `/` too. Other services resolve `.` and
    /// `..` and then encode on top of the already encoded path.
    fn canonical_path(&self, path: &str) -> String {
        if self.is_s3() {
            let path = decode(path, true);
            let segments: Vec<String> = path.split(|byte| *byte == b'/').map(strict).collect();
            return segments.join("/");
        }
        let mut kept: Vec<String> = vec![];
        for segment in path.split('/') {
            match segment {
                "" | "." => {}
                ".." => {
                    kept.pop();
                }
                segment => kept.push(strict(segment)),
            }
        }
        let folder = path.ends_with('/') && !kept.is_empty();
        format!("/{}{}", kept.join("/"), if folder { "/" } else { "" })
    }

    /// AWS reads `+` in a query as a space. S3 only looks at the first value of a repeated parameter.
    fn canonical_query(&self, query: &str) -> String {
        let mut pairs: Vec<(String, String)> = vec![];
        for (name, value) in segments(query).filter(|(name, _)| !name.is_empty()) {
            let encode = |text: &str| strict(decode(text, true));
            let name = encode(name);
            if !self.is_s3() || pairs.iter().all(|(known, _)| *known != name) {
                pairs.push((name, encode(value.unwrap_or(""))));
            }
        }
        pairs.sort();
        let pairs: Vec<String> = pairs.into_iter().map(|(n, v)| format!("{n}={v}")).collect();
        pairs.join("&")
    }
}

#[cfg(test)]
mod tests {
    use s1post_core::{Body, Headers, WireUrl};

    use super::*;

    fn scope(service: &str) -> Scope {
        Scope {
            secret_key: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY".into(),
            date_time: "20130524T000000Z".into(),
            region: "us-east-1".into(),
            service: service.into(),
        }
    }

    /// "Example: GET Object" in the S3 API Reference. This example also signs `Range`, while `awsv4::sign`
    /// does not, so it has to be tested here.
    #[test]
    fn s3_get_object_with_range() {
        let empty = hex(&hash(MessageDigest::sha256(), b"").unwrap());
        let headers = [
            ("host", "examplebucket.s3.amazonaws.com"),
            ("range", "bytes=0-9"),
            ("x-amz-content-sha256", &empty),
            ("x-amz-date", "20130524T000000Z"),
        ]
        .map(|(name, value)| (name.to_string(), value.to_string()));
        let request = Request {
            method: "GET".into(),
            url: WireUrl {
                scheme: "https".into(),
                username: None,
                password: None,
                host: "examplebucket.s3.amazonaws.com".into(),
                port: None,
                path: "/test.txt".into(),
                query: None,
                fragment: None,
            },
            headers: Headers::new(),
            body: Body::empty(),
        };
        assert_eq!(
            scope("s3").signature(&request, &headers, &empty).unwrap(),
            "f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41"
        );
    }

    #[test]
    fn canonical_path_depends_on_service() {
        for (path, s3, other) in [
            ("/", "/", "/"),
            ("/a//b/../c/./d", "/a//b/../c/./d", "/a/c/d"),
            ("/a/", "/a/", "/a/"),
            ("/a/..", "/a/..", "/"),
            ("/a%20b*", "/a%20b%2A", "/a%2520b%2A"),
        ] {
            assert_eq!(scope("s3").canonical_path(path), s3);
            assert_eq!(scope("execute-api").canonical_path(path), other);
        }
    }
}
