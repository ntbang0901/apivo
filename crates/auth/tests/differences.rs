//! Deliberate differences from the reference, whose way produces signatures that servers reject.

#[allow(dead_code)]
mod common;

use common::*;
use s1post_core::{Body, Request};
use serde_json::{Value, json};

fn aws(extra: Value) -> s1post_core::Auth {
    let mut params = json!({"accessKey": "AK", "secretKey": "SK", "service": "svc"});
    params
        .as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    auth("awsv4", params)
}

fn signature(request: &Request) -> String {
    let query = request.url.query.as_deref().unwrap_or("");
    let (_, signature) = query.split_once("X-Amz-Signature=").unwrap();
    signature.to_string()
}

/// The reference always signs as if the body were empty when the signature goes into the URL.
#[test]
fn aws_url_signature_covers_the_body_except_for_s3() {
    let sign_url = |service: &str, body: &str| {
        let mut request = request("POST", "https://a.amazonaws.com/");
        request.body = Body::from(body.to_string());
        let auth = aws(json!({"service": service, "addAuthDataToQuery": true}));
        sign(&auth, &mut request, 0, "").unwrap();
        signature(&request)
    };
    assert_ne!(sign_url("svc", "a"), sign_url("svc", "b"));
    // S3 writes UNSIGNED-PAYLOAD in the string to sign, so the URL works with any body.
    assert_eq!(sign_url("s3", "a"), sign_url("s3", "b"));
}

/// The reference takes the user's `Date` header as the signing time, so an old time is rejected by AWS.
#[test]
fn aws_uses_the_clock_not_the_date_header() {
    let mut request = request("GET", "https://a.amazonaws.com/");
    request
        .headers
        .push("Date", "Tue, 27 Mar 2007 19:36:42 +0000");
    request.headers.push("x-amz-date", "20000101T000000Z");
    sign(&aws(json!({})), &mut request, 1_700_000_000, "").unwrap();
    let dates: Vec<&str> = request.headers.get_all("X-Amz-Date").collect();
    assert_eq!(dates, ["20231114T221320Z"]);
    assert!(authorization(&request).contains("SignedHeaders=date;host;x-amz-date,"));
}

/// Pasting an already signed URL: the reference signs again with the old time in that URL, so the new signature has expired too.
#[test]
fn aws_replaces_a_signature_already_in_the_url() {
    let signed = |in_url: bool| {
        let old = "https://a.amazonaws.com/?b=1&X-Amz-Date=20000101T000000Z&X-Amz-Algorithm=A\
                   &X-Amz-Credential=old&X-Amz-SignedHeaders=host&X-Amz-Signature=old\
                   &X-Amz-Expires=60";
        let mut request = request("GET", old);
        let auth = aws(json!({"addAuthDataToQuery": in_url}));
        sign(&auth, &mut request, 1_700_000_000, "").unwrap();
        request.url.query.unwrap()
    };
    assert_eq!(signed(false), "b=1&X-Amz-Expires=60");
    let query = signed(true);
    let names: Vec<&str> = query
        .split('&')
        .map(|p| p.split('=').next().unwrap())
        .collect();
    let expected = [
        "b",
        "X-Amz-Expires",
        "X-Amz-Date",
        "X-Amz-Algorithm",
        "X-Amz-Credential",
        "X-Amz-SignedHeaders",
        "X-Amz-Signature",
    ];
    assert_eq!(names, expected);
    assert!(query.contains("X-Amz-Date=20231114T221320Z"), "{query}");
}

fn oauth1(url: &str, extra: Value) -> Request {
    let mut params =
        json!({"consumerKey": "k", "consumerSecret": "s", "nonce": "n", "timestamp": "1"});
    params
        .as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    let mut request = request("GET", url);
    sign(&auth("oauth1", params), &mut request, 0, "").unwrap();
    request
}

/// A server can only verify the signature when it knows the signature method.
#[test]
fn oauth1_sends_the_default_signature_method() {
    let blank = oauth1("http://a/", json!({"signatureMethod": ""}));
    let chosen = oauth1("http://a/", json!({"signatureMethod": "HMAC-SHA1"}));
    assert_eq!(blank.url, chosen.url);
    let query = blank.url.query.unwrap();
    assert!(
        query.contains("oauth_signature_method=HMAC-SHA1"),
        "{query}"
    );
}

/// RFC 5849 section 3.4.1.2: only the default port of the matching scheme is dropped.
#[test]
fn oauth1_signs_a_port_that_is_not_the_default() {
    let header =
        |url: &str| authorization(&oauth1(url, json!({"addParamsToHeader": true}))).to_string();
    assert_ne!(header("https://a:80/"), header("https://a/"));
    assert_eq!(header("https://a:443/"), header("https://a/"));
    assert_eq!(header("http://A:80/"), header("http://a/"));
}

/// A hand-written body counts as parameters when `Content-Type` is urlencoded (RFC 5849 section 3.4.1.3.1).
#[test]
fn oauth1_signs_typed_form_bodies() {
    let sign_body = |body: &str| {
        let mut request = request("POST", "http://a/");
        request.headers.push(
            "content-type",
            "Application/X-WWW-Form-Urlencoded; charset=utf-8",
        );
        request.body = Body::from(body.to_string());
        let params =
            json!({"consumerKey": "k", "consumerSecret": "s", "nonce": "n", "timestamp": "1"});
        sign(&auth("oauth1", params), &mut request, 0, "").unwrap();
        String::from_utf8(request.body.read_all().unwrap().to_vec()).unwrap()
    };
    let (one, two) = (sign_body("a=1"), sign_body("a=2"));
    assert!(one.starts_with("a=1&oauth_consumer_key=k&"), "{one}");
    assert_ne!(
        one.rsplit_once('=').unwrap().1,
        two.rsplit_once('=').unwrap().1
    );
}

/// With no algorithm chosen, the reference sends an empty header.
#[test]
fn hawk_defaults_to_sha256() {
    let header = |algorithm: &str| {
        let mut request = request("GET", "http://a/");
        let params = json!({"authId": "i", "authKey": "k", "algorithm": algorithm});
        sign(&auth("hawk", params), &mut request, 0, "n").unwrap();
        authorization(&request).to_string()
    };
    assert_eq!(header(""), header("sha256"));
    assert_ne!(header(""), header("sha1"));
}
