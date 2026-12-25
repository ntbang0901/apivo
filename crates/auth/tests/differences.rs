//! Những chỗ cố ý làm khác Postman vì cách của Postman cho ra chữ ký mà server từ chối.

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

/// Postman luôn ký như body rỗng khi đặt chữ ký vào URL.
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
    // S3 ghi UNSIGNED-PAYLOAD trong chuỗi ký nên URL dùng được với mọi body.
    assert_eq!(sign_url("s3", "a"), sign_url("s3", "b"));
}

/// Postman lấy header `Date` của người dùng làm giờ ký, nên giờ cũ bị AWS từ chối.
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

/// Dán một URL đã ký sẵn: Postman ký lại bằng giờ cũ trong URL đó nên chữ ký mới cũng hết hạn.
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

/// Đường dẫn được ký đúng như gửi đi: `%27` là `%2527` trong chuỗi ký.
#[test]
fn aws_signs_the_quote_as_it_is_sent() {
    let sign_path = |path: &str| {
        let mut request = request("GET", &format!("https://a.amazonaws.com/{path}"));
        sign(&aws(json!({})), &mut request, 0, "").unwrap();
        authorization(&request).to_string()
    };
    assert_ne!(sign_path("it%27s"), sign_path("it's"));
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

/// Server chỉ kiểm được chữ ký khi biết cách ký.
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

/// RFC 5849 mục 3.4.1.2: chỉ bỏ cổng mặc định của đúng scheme.
#[test]
fn oauth1_signs_a_port_that_is_not_the_default() {
    let header =
        |url: &str| authorization(&oauth1(url, json!({"addParamsToHeader": true}))).to_string();
    assert_ne!(header("https://a:80/"), header("https://a/"));
    assert_eq!(header("https://a:443/"), header("https://a/"));
    assert_eq!(header("http://A:80/"), header("http://a/"));
}

/// Body gõ tay cũng là tham số khi `Content-Type` là urlencoded (RFC 5849 mục 3.4.1.3.1).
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

/// Chưa chọn thuật toán thì Postman gửi header rỗng.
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
