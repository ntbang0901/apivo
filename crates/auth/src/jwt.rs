use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use openssl::{
    ecdsa::EcdsaSig,
    hash::MessageDigest,
    nid::Nid,
    pkey::{Id, PKey, Private},
    rsa::Padding,
    sign::{RsaPssSaltlen, Signer},
};
use s1post_core::{Auth, Request};
use serde_json::{Map, Value};

use crate::{
    AuthError, SignContext,
    crypto::{base64_lenient, hash, hmac},
    js_json::stringify,
    keys,
    params::{filled, object, required},
    query,
    simple::{set_authorization, unknown_place},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Hmac,
    Rsa,
    RsaPss,
    Ecdsa,
}

#[derive(Clone, Copy)]
pub struct Algorithm {
    name: &'static str,
    pub family: Family,
    digest: Digest,
}

type Digest = fn() -> MessageDigest;

const ALGORITHMS: [(&str, Family, Digest); 12] = [
    ("HS256", Family::Hmac, MessageDigest::sha256),
    ("HS384", Family::Hmac, MessageDigest::sha384),
    ("HS512", Family::Hmac, MessageDigest::sha512),
    ("RS256", Family::Rsa, MessageDigest::sha256),
    ("RS384", Family::Rsa, MessageDigest::sha384),
    ("RS512", Family::Rsa, MessageDigest::sha512),
    ("PS256", Family::RsaPss, MessageDigest::sha256),
    ("PS384", Family::RsaPss, MessageDigest::sha384),
    ("PS512", Family::RsaPss, MessageDigest::sha512),
    ("ES256", Family::Ecdsa, MessageDigest::sha256),
    ("ES384", Family::Ecdsa, MessageDigest::sha384),
    ("ES512", Family::Ecdsa, MessageDigest::sha512),
];

impl Algorithm {
    pub fn find(wanted: &str) -> Result<Self, AuthError> {
        ALGORITHMS
            .iter()
            .find(|(name, ..)| *name == wanted)
            .map(|&(name, family, digest)| Self {
                name,
                family,
                digest,
            })
            .ok_or_else(|| AuthError::Invalid(format!("thuật toán JWT không hỗ trợ: {wanted}")))
    }
}

pub fn sign(auth: &Auth, request: &mut Request, _: &SignContext<'_>) -> Result<(), AuthError> {
    let algorithm = Algorithm::find(&required(auth, "algorithm", "thuật toán JWT")?)?;
    let header = object(auth, "header", "header của JWT")?;
    let payload = object(auth, "payload", "payload của JWT")?;
    let token = if algorithm.family == Family::Hmac {
        let secret = required(auth, "secret", "secret của JWT")?;
        let secret = if auth.flag("isSecretBase64Encoded") {
            base64_lenient(&secret)
        } else {
            secret.into_bytes()
        };
        encode(algorithm, header, &payload, |input| {
            hmac((algorithm.digest)(), &secret, input)
        })?
    } else {
        let key = keys::load(&required(auth, "privateKey", "khóa riêng của JWT")?)?;
        encode_with_key(algorithm, header, &payload, &key)?
    };
    match filled(auth, "addTokenTo").as_deref() {
        None | Some("header") => {
            let value = match auth.text("headerPrefix").as_deref() {
                Some("") => token,
                Some(prefix) => format!("{prefix} {token}"),
                None => format!("Bearer {token}"),
            };
            set_authorization(request, value);
        }
        Some("queryParam") => {
            let key = filled(auth, "queryParamKey").unwrap_or("token".into());
            query::replace(&mut request.url, &key, Some(&token));
        }
        Some(_) => return Err(unknown_place()),
    }
    Ok(())
}

pub fn encode_with_key(
    algorithm: Algorithm,
    header: Map<String, Value>,
    payload: &Map<String, Value>,
    key: &PKey<Private>,
) -> Result<String, AuthError> {
    encode(algorithm, header, payload, |input| {
        sign_with_key(algorithm, key, input)
    })
}

fn encode(
    algorithm: Algorithm,
    mut header: Map<String, Value>,
    payload: &Map<String, Value>,
    signature: impl Fn(&[u8]) -> Result<Vec<u8>, AuthError>,
) -> Result<String, AuthError> {
    header.insert("alg".into(), algorithm.name.into());
    let input = format!(
        "{}.{}",
        BASE64_URL_SAFE_NO_PAD.encode(stringify(&header)),
        BASE64_URL_SAFE_NO_PAD.encode(stringify(payload)),
    );
    let signature = BASE64_URL_SAFE_NO_PAD.encode(signature(input.as_bytes())?);
    Ok(format!("{input}.{signature}"))
}

fn sign_with_key(
    algorithm: Algorithm,
    key: &PKey<Private>,
    input: &[u8],
) -> Result<Vec<u8>, AuthError> {
    let digest = (algorithm.digest)();
    let wrong_key =
        |needed: &str| AuthError::Invalid(format!("{} cần khóa riêng {needed}", algorithm.name));
    if algorithm.family == Family::Ecdsa {
        let (curve, name, size) = match algorithm.name {
            "ES256" => (Nid::X9_62_PRIME256V1, "EC đường cong P-256", 32),
            "ES384" => (Nid::SECP384R1, "EC đường cong P-384", 48),
            _ => (Nid::SECP521R1, "EC đường cong P-521", 66),
        };
        let key = key.ec_key().map_err(|_| wrong_key(name))?;
        if key.group().curve_name() != Some(curve) {
            return Err(wrong_key(name));
        }
        // JWT ghép thẳng r và s có độ dài cố định, còn OpenSSL trả về DER (RFC 7518 mục 3.4).
        let signature = EcdsaSig::sign(&hash(digest, input)?, &key)?;
        return Ok([
            signature.r().to_vec_padded(size)?,
            signature.s().to_vec_padded(size)?,
        ]
        .concat());
    }
    if key.id() != Id::RSA {
        return Err(wrong_key("RSA"));
    }
    let mut signer = Signer::new(digest, key)?;
    if algorithm.family == Family::RsaPss {
        signer.set_rsa_padding(Padding::PKCS1_PSS)?;
        signer.set_rsa_pss_saltlen(RsaPssSaltlen::DIGEST_LENGTH)?;
        signer.set_rsa_mgf1_md(digest)?;
    }
    Ok(signer.sign_oneshot_to_vec(input)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc_7515_a1_hmac_with_base64_key() {
        let key = "AyM1SysPpbyDfgZld3umj1qzKObwVMkoqQ-EstJQLr_T-1qS0gZH75aKtMN3Yj0iPS4hcgUuTwjAzZr1Z9CAow";
        let input = [
            "{\"typ\":\"JWT\",\r\n \"alg\":\"HS256\"}",
            "{\"iss\":\"joe\",\r\n \"exp\":1300819380,\r\n \"http://example.com/is_root\":true}",
        ]
        .map(|part| BASE64_URL_SAFE_NO_PAD.encode(part))
        .join(".");
        let mac = hmac(
            MessageDigest::sha256(),
            &base64_lenient(key),
            input.as_bytes(),
        )
        .unwrap();
        assert_eq!(
            BASE64_URL_SAFE_NO_PAD.encode(mac),
            "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"
        );
    }
}
