//! The original examples from the documents of each type. Each test names its source.

#[allow(dead_code)]
mod common;

use common::*;
use openssl::{hash::MessageDigest, pkey::PKey, sign::Signer};
use s1post_core::{Body, Request};
use serde_json::json;

fn signed(request: Request, kind: &str, params: serde_json::Value, seconds: u64) -> Request {
    let mut request = request;
    sign(&auth(kind, params), &mut request, seconds, "nonce").unwrap();
    request
}

/// RFC 7617 sections 2 and 2.1.
#[test]
fn basic_rfc_7617() {
    for (username, password, expected) in [
        (
            "Aladdin",
            "open sesame",
            "Basic QWxhZGRpbjpvcGVuIHNlc2FtZQ==",
        ),
        ("test", "123£", "Basic dGVzdDoxMjPCow=="),
    ] {
        let params = json!({"username": username, "password": password});
        let request = signed(request("GET", "http://a/"), "basic", params, 0);
        assert_eq!(authorization(&request), expected);
    }
}

/// RFC 6750 section 2.1.
#[test]
fn bearer_rfc_6750() {
    let request = signed(
        request("GET", "http://a/"),
        "bearer",
        json!({"token": "mF_9.B5f-4.1JqM"}),
        0,
    );
    assert_eq!(authorization(&request), "Bearer mF_9.B5f-4.1JqM");
}

/// The three calls of RFC 5849 section 1.2.
#[test]
fn oauth1_rfc_5849_whole_flow() {
    let common = json!({
        "consumerKey": "dpf43f3p2l4k3l03", "consumerSecret": "kd94hf93k423kf44",
        "signatureMethod": "HMAC-SHA1", "realm": "Photos", "addParamsToHeader": true,
    });
    for (method, url, extra, signature) in [
        (
            "POST",
            "https://photos.example.net/initiate",
            json!({"timestamp": "137131200", "nonce": "wIjqoS", "callback": "http://printer.example.com/ready"}),
            "74KNZJeDHnMBp0EMJ9ZHt%2FXKycU%3D",
        ),
        (
            "POST",
            "https://photos.example.net/token",
            json!({"timestamp": "137131201", "nonce": "walatlh", "token": "hh5s93j4hdidpola",
                "tokenSecret": "hdhd0244k9j7ao03", "verifier": "hfdp7dh39dks9884"}),
            "gKgrFCywp7rO0OXSjdot%2FIHF7IU%3D",
        ),
        (
            "GET",
            "http://photos.example.net/photos?file=vacation.jpg&size=original",
            json!({"timestamp": "137131202", "nonce": "chapoH", "token": "nnch734d00sl2jdk",
                "tokenSecret": "pfkkdhi9sl3r4s00"}),
            "MdpQcU8iPSUjWoN%2FUDMsK2sui9I%3D",
        ),
    ] {
        let mut params = common.clone();
        params
            .as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        let request = signed(request(method, url), "oauth1", params, 0);
        let header = authorization(&request);
        assert!(
            header.starts_with(r#"OAuth realm="Photos",oauth_consumer_key="dpf43f3p2l4k3l03","#)
        );
        assert!(
            header.ends_with(&format!(r#"oauth_signature="{signature}""#)),
            "{header}"
        );
    }
}

/// The base string of RFC 5849 section 3.4.1.1. The signature printed in that section of the RFC does not match
/// that very string, so it is recomputed here from the string.
#[test]
fn oauth1_rfc_5849_base_string() {
    let base = "POST&http%3A%2F%2Fexample.com%2Frequest&a2%3Dr%2520b%26a3%3D2%2520q\
        %26a3%3Da%26b5%3D%253D%25253D%26c%2540%3D%26c2%3D%26oauth_consumer_\
        key%3D9djdj82h48djs9d2%26oauth_nonce%3D7d8f3e4a%26oauth_signature_m\
        ethod%3DHMAC-SHA1%26oauth_timestamp%3D137131201%26oauth_token%3Dkkk\
        9d7dh3k39sjv7";
    let key = PKey::hmac(b"j49sk3j29djd&dh893hdasih9").unwrap();
    let mut hmac = Signer::new(MessageDigest::sha1(), &key).unwrap();
    let expected = base64_text(&hmac.sign_oneshot_to_vec(base.as_bytes()).unwrap());

    let mut original = request(
        "POST",
        "http://example.com/request?b5=%3D%253D&a3=a&c%40=&a2=r%20b",
    );
    original
        .headers
        .push("Content-Type", "application/x-www-form-urlencoded");
    original.body = Body::from("c2&a3=2+q");
    let params = json!({
        "consumerKey": "9djdj82h48djs9d2", "consumerSecret": "j49sk3j29djd",
        "token": "kkk9d7dh3k39sjv7", "tokenSecret": "dh893hdasih9", "realm": "Example",
        "signatureMethod": "HMAC-SHA1", "timestamp": "137131201", "nonce": "7d8f3e4a",
        "addParamsToHeader": true, "disableHeaderEncoding": true,
    });
    let request = signed(original, "oauth1", params, 0);
    let ending = format!(r#"oauth_signature="{expected}""#);
    assert!(authorization(&request).ends_with(&ending));
    assert_eq!(&request.body.read_all().unwrap()[..], b"c2&a3=2+q");
}

/// https://github.com/mozilla/hawk/blob/main/API.md, "Protocol Example" and "Payload Validation".
#[test]
fn hawk_api_document() {
    let params = json!({
        "authId": "dh37fgj492je", "authKey": "werxhqb98rpaxn39848xrunpaw3489ruxnpa98w4rxn",
        "algorithm": "sha256", "nonce": "j4h3g2", "extraData": "some-app-ext-data",
        "includePayloadHash": true,
    });
    let url = "http://example.com:8000/resource/1?b=1&a=2";
    let get = signed(request("GET", url), "hawk", params.clone(), 1_353_832_234);
    assert_eq!(
        authorization(&get),
        r#"Hawk id="dh37fgj492je", ts="1353832234", nonce="j4h3g2", ext="some-app-ext-data", mac="6R4rV5iE+NPoym+WwjeHzjAGXUtLNIxmo1vpMofpLAE=""#
    );

    let mut post = request("POST", url);
    post.headers.push("Content-Type", "text/plain");
    post.body = Body::from("Thank you for flying Hawk");
    let post = signed(post, "hawk", params, 1_353_832_234);
    assert_eq!(
        authorization(&post),
        r#"Hawk id="dh37fgj492je", ts="1353832234", nonce="j4h3g2", hash="Yi9LfIIFRtBEPt74PVmbTF/xVAwPn7ub15ePICfgnuY=", ext="some-app-ext-data", mac="aSe1DERmZuRl3pI36/9BdZmnErTw3sNzOOAUlfeKjVw=""#
    );
}

/// "Create a signed AWS API request" in the AWS IAM User Guide (IAM ListUsers, 2015-08-30).
#[test]
fn aws_list_users() {
    let mut original = request(
        "GET",
        "https://iam.amazonaws.com/?Action=ListUsers&Version=2010-05-08",
    );
    original.headers.push(
        "Content-Type",
        "application/x-www-form-urlencoded; charset=utf-8",
    );
    let params = json!({
        "accessKey": "AKIDEXAMPLE", "secretKey": "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY",
        "region": "us-east-1", "service": "iam",
    });
    let request = signed(original, "awsv4", params, 1_440_938_160);
    assert_eq!(
        authorization(&request),
        "AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/20150830/us-east-1/iam/aws4_request, \
         SignedHeaders=content-type;host;x-amz-date, \
         Signature=5d672d79c15b13162d9279b0855cfba6789a8edb4c82c400e06b5924a6f2b5d7"
    );
    assert_eq!(request.headers.get("X-Amz-Date"), Some("20150830T123600Z"));
}

/// The GET examples in "Authenticating Requests: Using the Authorization Header", S3 API Reference.
/// The access key is not part of the signed string, so a name other than the document's is used.
#[test]
fn aws_s3_get_examples() {
    let params = json!({
        "accessKey": "AKIDEXAMPLE", "secretKey": "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
        "region": "us-east-1", "service": "s3",
    });
    for (target, signature) in [
        (
            "?lifecycle",
            "fea454ca298b7da1c68078a5d1bdbfbbe0d65c699e0f91ac7a200a0136783543",
        ),
        (
            "?max-keys=2&prefix=J",
            "34b48302e7b5fa45bde8084f4b7868a86f0a534bc59db6670ed5711ef69dc6f7",
        ),
    ] {
        let url = format!("https://examplebucket.s3.amazonaws.com/{target}");
        let request = signed(request("GET", &url), "awsv4", params.clone(), 1_369_353_600);
        assert_eq!(
            authorization(&request),
            format!(
                "AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/20130524/us-east-1/s3/aws4_request, \
                 SignedHeaders=host;x-amz-content-sha256;x-amz-date, Signature={signature}"
            )
        );
    }
}

/// https://github.com/awslabs/aws-c-auth, tests/aws-signing-test-suite/v4: get-vanilla and
/// get-vanilla-query-order-key-case, each signed once into a header and once into the URL.
#[test]
fn aws_signing_test_suite() {
    let params = |in_url: bool| {
        json!({
            "accessKey": "AKIDEXAMPLE", "secretKey": "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY",
            "region": "us-east-1", "service": "service", "addAuthDataToQuery": in_url,
        })
    };
    for (target, header_signature, url_signature) in [
        (
            "/?",
            "5fa00fa31553b73ebf1942676e86291e8372ff2a2260956d9b8aae1d763fbf31",
            "e93c787ed7f371d5c6b165c1b38ede9550f4dce4144713e844b25b7192d3865d",
        ),
        (
            "/?Param2=value2&Param1=value1&",
            "b97d918cfa904a5beff61c982a1b6f458b799221646efd99d3219ec94cdf2500",
            "86012e2c9ad4d77369f5d81c11f75158aae4f895a085212cc6d3f923d300bed5",
        ),
    ] {
        let url = format!("https://example.amazonaws.com{target}");
        let plain = request("GET", url.trim_end_matches(['&', '?']));
        let request = signed(plain, "awsv4", params(false), 1_440_938_160);
        assert!(
            authorization(&request).ends_with(&format!("Signature={header_signature}")),
            "{target}"
        );

        let expiring = common::request("GET", &format!("{url}X-Amz-Expires=3600"));
        let request = signed(expiring, "awsv4", params(true), 1_440_938_160);
        let query = request.url.query.as_deref().unwrap();
        assert!(
            query.ends_with(&format!("&X-Amz-Signature={url_signature}")),
            "{query}"
        );
        assert_eq!(request.headers.get("Authorization"), None);
    }
}

/// https://github.com/akamai/AkamaiOPEN-edgegrid-python, akamai/edgegrid/test/testcases.json.
#[test]
fn edgegrid_akamai_test_cases() {
    let d = |count: usize| "d".repeat(count);
    for (method, path, headers, body, signature) in [
        (
            "GET",
            "/",
            vec![],
            String::new(),
            "tL+y4hxyHxgWVD30X3pWnGKHcPzmrIF+LThiAOhMxYU=",
        ),
        (
            "GET",
            "/testapi/v1/t1?p1=1&p2=2",
            vec![],
            String::new(),
            "hKDH1UlnQySSHjvIcZpDMbQHihTQ0XyVAKZaApabdeA=",
        ),
        (
            "POST",
            "/testapi/v1/t3",
            vec![],
            "data".repeat(8),
            "hXm4iCxtpN22m4cbZb4lVLW5rhX8Ca82vCFqXzSTPe4=",
        ),
        (
            "POST",
            "/testapi/v1/t3",
            vec![],
            d(2049),
            "6Q6PiTipLae6n4GsSIDTCJ54bEbHUBp+4MUXrbQCBoY=",
        ),
        (
            "POST",
            "/testapi/v1/t3",
            vec![],
            d(2048),
            "6Q6PiTipLae6n4GsSIDTCJ54bEbHUBp+4MUXrbQCBoY=",
        ),
        (
            "POST",
            "/testapi/v1/t6",
            vec![],
            String::new(),
            "1gEDxeQGD5GovIkJJGcBaKnZ+VaPtrc4qBUHixjsPCQ=",
        ),
        (
            "PUT",
            "/testapi/v1/t6",
            vec![],
            "P".repeat(31),
            "GNBWEYSEWOLtu+7dD52da2C39aX/Jchpon3K/AmBqBU=",
        ),
        (
            "PATCH",
            "/testapi/v1/t6",
            vec![],
            "P".repeat(31),
            "JIl05ImY1AOnMtmw+9LKgaFA8mnzsEKabbnHmI8LsQ4=",
        ),
        (
            "GET",
            "/testapi/v1/t4",
            vec![("X-Test1", "test-simple-header")],
            String::new(),
            "8F9AybcRw+PLxnvT+H0JRkjROrrUgsxJTnRXMzqvcwY=",
        ),
        (
            "GET",
            "/testapi/v1/t4",
            vec![("X-Test1", "\"     test-header-with-spaces     \"")],
            String::new(),
            "ucq2AbjCNtobHfCTuS38fdkl5UDdWHZhQX46fYR8CqI=",
        ),
        (
            "GET",
            "/testapi/v1/t4",
            vec![("X-Test1", "     first-thing      second-thing")],
            String::new(),
            "WtnneL539UadAAOJwnsXvPqT4Kt6z7HMgBEwAFpt3+c=",
        ),
        (
            "GET",
            "/testapi/v1/t4",
            vec![("X-Test2", "t2"), ("X-Test1", "t1"), ("X-Test3", "t3")],
            String::new(),
            "Wus73Nx8jOYM+kkBFF2q8D1EATRIMr0WLWwpLBgkBqY=",
        ),
        (
            "GET",
            "/testapi/v1/t5",
            vec![
                ("X-Test2", "t2"),
                ("X-Test1", "t1"),
                ("X-Test3", "t3"),
                ("X-Extra", "no"),
            ],
            String::new(),
            "Knd/jc0A5Ghhizjayr0AUUvl2MZjBpS3FDSzvtq4Ixc=",
        ),
        (
            "GET",
            "/testapi/v1/configs/111;222;333?from=12345&limit=200000",
            vec![],
            String::new(),
            "pmQF7Is2+O4r/mMojPR4yeF58BrempNNoBX5/DT0Fxs=",
        ),
    ] {
        let host = "https://akaa-baseurl-xxxxxxxxxxx-xxxxxxxxxxxxx.luna.akamaiapis.net";
        let mut original = request(method, &format!("{host}{path}"));
        original.headers = headers.into_iter().collect();
        original.body = Body::from(body);
        let params = json!({
            "clientToken": "akab-client-token-xxx-xxxxxxxxxxxxxxxx",
            "clientSecret": "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx=",
            "accessToken": "akab-access-token-xxx-xxxxxxxxxxxxxxxx",
            "nonce": "nonce-xx-xxxx-xxxx-xxxx-xxxxxxxxxxxx",
            "headersToSign": "X-Test1,X-Test2,X-Test3", "maxBodySize": 2048,
        });
        // The time 20140321T19:34:21+0000 comes from the clock.
        let request = signed(original, "edgegrid", params, 1_395_430_461);
        assert_eq!(
            authorization(&request),
            format!(
                "EG1-HMAC-SHA256 client_token=akab-client-token-xxx-xxxxxxxxxxxxxxxx;\
                 access_token=akab-access-token-xxx-xxxxxxxxxxxxxxxx;\
                 timestamp=20140321T19:34:21+0000;\
                 nonce=nonce-xx-xxxx-xxxx-xxxx-xxxxxxxxxxxx;signature={signature}"
            ),
            "{method} {path}"
        );
    }
}

/// The default example of https://jwt.io, using the JWS structure of RFC 7515.
#[test]
fn jwt_hs256_from_jwt_io() {
    let params = json!({
        "algorithm": "HS256", "secret": "your-256-bit-secret", "header": r#"{"alg":"none","typ":"JWT"}"#,
        "payload": {"sub": "1234567890", "name": "John Doe", "iat": 1516239022},
    });
    let request = signed(request("GET", "http://a/"), "jwt", params, 0);
    assert_eq!(
        authorization(&request),
        "Bearer eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.\
         eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiaWF0IjoxNTE2MjM5MDIyfQ.\
         SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c"
    );
}
