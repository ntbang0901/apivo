use openssl::{hash::MessageDigest, pkey::Id, sign::Signer};
use s1post_core::{Auth, Body, Request, WireUrl};

use crate::{
    AuthError, SignContext,
    crypto::{base64, hash_body, hmac},
    keys,
    params::{filled, required},
    query::{append, decode, segments, strict},
    time::seconds,
};

/// Parameters the signature sets itself. Ones already in the URL or body are replaced, not signed on top.
const OWN: [&str; 10] = [
    "oauth_consumer_key",
    "oauth_token",
    "oauth_signature_method",
    "oauth_timestamp",
    "oauth_nonce",
    "oauth_version",
    "oauth_body_hash",
    "oauth_callback",
    "oauth_verifier",
    "oauth_signature",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scheme {
    Hmac,
    Rsa,
    Plain,
}

/// OAuth 1.0a theo RFC 5849.
pub fn sign(
    auth: &Auth,
    request: &mut Request,
    context: &SignContext<'_>,
) -> Result<(), AuthError> {
    let consumer_key = required(auth, "consumerKey", "consumer key")?;
    let method_name = filled(auth, "signatureMethod").unwrap_or("HMAC-SHA1".into());
    let (scheme, digest) = signature_method(&method_name)?;
    let form = is_form(request);

    let mut own = vec![
        ("oauth_consumer_key", consumer_key),
        ("oauth_token", filled(auth, "token").unwrap_or_default()),
        ("oauth_signature_method", method_name),
        (
            "oauth_timestamp",
            filled(auth, "timestamp").unwrap_or(seconds(context.now).to_string()),
        ),
        (
            "oauth_nonce",
            filled(auth, "nonce").unwrap_or_else(|| (context.nonce)(11)),
        ),
        ("oauth_version", filled(auth, "version").unwrap_or_default()),
    ];
    // A form body is already in the base string, so it is not hashed too. PLAINTEXT has no hash function.
    if auth.flag("includeBodyHash") && !form && scheme != Scheme::Plain {
        let hash = hash_body(digest, &request.body, None, b"", b"")?;
        own.push(("oauth_body_hash", base64(hash)));
    }
    for (name, key) in [
        ("oauth_callback", "callback"),
        ("oauth_verifier", "verifier"),
    ] {
        if let Some(value) = filled(auth, key) {
            own.push((name, value));
        }
    }
    if !auth.flag("addEmptyParamsToSign") {
        own.retain(|(_, value)| !value.is_empty());
    }

    let body = if form {
        request.body.read_all()?
    } else {
        Default::default()
    };
    let body = String::from_utf8_lossy(&body);
    let url = without_own_params(&request.url);
    let query = url.query.as_deref().unwrap_or("");
    let mut signed: Vec<(String, String)> = [query, &body]
        .into_iter()
        .flat_map(decoded)
        .filter(|(name, _)| !is_own(name))
        .map(|(name, value)| (strict(name), strict(value.unwrap_or_default())))
        .chain(
            own.iter()
                .map(|(name, value)| (name.to_string(), strict(value))),
        )
        .collect();
    signed.sort();
    let signed: Vec<String> = signed
        .into_iter()
        .map(|(n, v)| format!("{n}={v}"))
        .collect();
    let base = format!(
        "{}&{}&{}",
        request.method.to_uppercase(),
        strict(format!("{}{}", url.origin().to_lowercase(), url.path)),
        strict(signed.join("&")),
    );
    let signature = signature(auth, scheme, digest, &base)?;
    own.push(("oauth_signature", signature));

    if auth.flag("addParamsToHeader") {
        request.url = url;
        request.headers.set("Authorization", header(auth, &own));
        return Ok(());
    }
    let pairs: Vec<String> = own
        .iter()
        .map(|(name, value)| match value.as_str() {
            "" => name.to_string(),
            value => format!("{name}={}", strict(value)),
        })
        .collect();
    request.url = url;
    if form && matches!(request.method.to_uppercase().as_str(), "POST" | "PUT") {
        let kept = body
            .split('&')
            .filter(|pair| !pair.is_empty() && !decoded(pair).any(|(name, _)| is_own(&name)));
        let all: Vec<&str> = kept.chain(pairs.iter().map(String::as_str)).collect();
        request.body = Body::from(all.join("&"));
    } else {
        append(&mut request.url, &pairs.join("&"));
    }
    Ok(())
}

fn signature_method(name: &str) -> Result<(Scheme, MessageDigest), AuthError> {
    Ok(match name {
        "HMAC-SHA1" => (Scheme::Hmac, MessageDigest::sha1()),
        "HMAC-SHA256" => (Scheme::Hmac, MessageDigest::sha256()),
        "HMAC-SHA512" => (Scheme::Hmac, MessageDigest::sha512()),
        "RSA-SHA1" => (Scheme::Rsa, MessageDigest::sha1()),
        "RSA-SHA256" => (Scheme::Rsa, MessageDigest::sha256()),
        "RSA-SHA512" => (Scheme::Rsa, MessageDigest::sha512()),
        "PLAINTEXT" => (Scheme::Plain, MessageDigest::sha1()),
        other => {
            return Err(AuthError::Invalid(format!(
                "unsupported OAuth 1.0 signature method: {other}"
            )));
        }
    })
}

fn signature(
    auth: &Auth,
    scheme: Scheme,
    digest: MessageDigest,
    base: &str,
) -> Result<String, AuthError> {
    if scheme == Scheme::Rsa {
        let key = keys::load(&required(auth, "privateKey", "OAuth 1.0 private key")?)?;
        if key.id() != Id::RSA {
            return Err(AuthError::Invalid(
                "this signature method needs an RSA private key".into(),
            ));
        }
        let mut signer = Signer::new(digest, &key)?;
        return Ok(base64(signer.sign_oneshot_to_vec(base.as_bytes())?));
    }
    let consumer = strict(required(auth, "consumerSecret", "consumer secret")?);
    let token = strict(filled(auth, "tokenSecret").unwrap_or_default());
    let key = format!("{consumer}&{token}");
    match scheme {
        Scheme::Plain => Ok(key),
        _ => Ok(base64(hmac(digest, key.as_bytes(), base.as_bytes())?)),
    }
}

fn header(auth: &Auth, own: &[(&str, String)]) -> String {
    let raw = auth.flag("disableHeaderEncoding");
    let realm = filled(auth, "realm").map(|realm| ("realm", realm));
    let fields: Vec<String> = realm
        .iter()
        .chain(own)
        .filter(|(_, value)| !value.is_empty())
        .map(|(name, value)| match raw {
            true => format!("{name}=\"{value}\""),
            false => format!("{name}=\"{}\"", strict(value)),
        })
        .collect();
    format!("OAuth {}", fields.join(","))
}

fn is_form(request: &Request) -> bool {
    let kind = request.headers.get("Content-Type").unwrap_or("");
    let kind = kind.split(';').next().unwrap_or("").trim();
    kind.eq_ignore_ascii_case("application/x-www-form-urlencoded")
}

fn is_own(name: &[u8]) -> bool {
    OWN.iter().any(|own| own.as_bytes() == name)
}

fn decoded(text: &str) -> impl Iterator<Item = (Vec<u8>, Option<Vec<u8>>)> {
    segments(text).map(|(name, value)| {
        let value = value.map(|value| decode(value, true));
        (decode(name, true), value)
    })
}

/// The URL that will be sent. The query is rewritten exactly as signed, so `+` becomes `%20`.
fn without_own_params(url: &WireUrl) -> WireUrl {
    let mut url = url.clone();
    if let Some(query) = url.query.take() {
        let kept: Vec<String> = decoded(&query)
            .filter(|(name, _)| !is_own(name))
            .map(|(name, value)| match value {
                Some(value) => format!("{}={}", strict(name), strict(value)),
                None => strict(name),
            })
            .collect();
        url.query = (query.is_empty() || !kept.is_empty()).then(|| kept.join("&"));
    }
    url
}
