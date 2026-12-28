//! Keys used in tests. Generated on each run, so the repository holds no private key.

use std::sync::LazyLock;

use openssl::{
    bn::BigNum,
    ec::{EcGroup, EcKey},
    ecdsa::EcdsaSig,
    hash::{MessageDigest, hash},
    nid::Nid,
    pkey::{PKey, Private},
    rsa::{Padding, Rsa},
    sign::{RsaPssSaltlen, Verifier},
    symm::Cipher,
};

static RSA: LazyLock<Rsa<Private>> = LazyLock::new(|| Rsa::generate(2048).unwrap());
static EC256: LazyLock<EcKey<Private>> = LazyLock::new(|| ec(Nid::X9_62_PRIME256V1));
static EC384: LazyLock<EcKey<Private>> = LazyLock::new(|| ec(Nid::SECP384R1));
static EC521: LazyLock<EcKey<Private>> = LazyLock::new(|| ec(Nid::SECP521R1));

fn ec(curve: Nid) -> EcKey<Private> {
    EcKey::generate(&EcGroup::from_curve_name(curve).unwrap()).unwrap()
}

/// A key by name. The part after the dash is the PEM form, so it does not matter here.
pub fn private(name: &str) -> PKey<Private> {
    match name.split('-').next().unwrap() {
        "rsa" => PKey::from_rsa(RSA.clone()),
        "ec256" => PKey::from_ec_key(EC256.clone()),
        "ec384" => PKey::from_ec_key(EC384.clone()),
        "ec521" => PKey::from_ec_key(EC521.clone()),
        other => panic!("there is no key {other}"),
    }
    .unwrap()
}

pub fn pem(name: &str) -> String {
    let key = private(name);
    let bytes = match name {
        "rsa-pkcs1" => RSA.private_key_to_pem(),
        "rsa-public" => RSA.public_key_to_pem(),
        "rsa-encrypted" => key.private_key_to_pem_pkcs8_passphrase(Cipher::aes_256_cbc(), b"x"),
        "ec256-sec1" => EC256.private_key_to_pem(),
        _ => key.private_key_to_pem_pkcs8(),
    };
    String::from_utf8(bytes.unwrap()).unwrap()
}

/// Verifies the JWT signature with OpenSSL itself, independently of this crate's code.
pub fn verifies(algorithm: &str, key: &PKey<Private>, input: &str, signature: &[u8]) -> bool {
    let digest = match &algorithm[2..] {
        "256" => MessageDigest::sha256(),
        "384" => MessageDigest::sha384(),
        _ => MessageDigest::sha512(),
    };
    if let Ok(ec) = key.ec_key() {
        let number = |bytes| BigNum::from_slice(bytes).unwrap();
        let (r, s) = signature.split_at(signature.len() / 2);
        let signature = EcdsaSig::from_private_components(number(r), number(s)).unwrap();
        let hashed = hash(digest, input.as_bytes()).unwrap();
        return signature.verify(&hashed, &ec).unwrap();
    }
    let mut verifier = Verifier::new(digest, key).unwrap();
    if algorithm.starts_with("PS") {
        verifier.set_rsa_padding(Padding::PKCS1_PSS).unwrap();
        // RFC 7518 section 3.5: the salt is as long as the hash.
        verifier
            .set_rsa_pss_saltlen(RsaPssSaltlen::DIGEST_LENGTH)
            .unwrap();
    }
    verifier
        .verify_oneshot(signature, input.as_bytes())
        .unwrap()
}

/// Opens a PKCS#1 v1.5 RSA signature: the result is the hash of the signed string.
pub fn open_rsa(signature: &[u8]) -> Vec<u8> {
    let mut opened = vec![0; RSA.size() as usize];
    let length = RSA
        .public_decrypt(signature, &mut opened, Padding::PKCS1)
        .unwrap();
    opened.truncate(length);
    opened
}
