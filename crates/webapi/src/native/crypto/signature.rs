//! Signatures, RSA-OAEP and key exchange: the things that need a key pair.

use openssl::{
    bn::BigNum,
    derive::Deriver,
    ecdsa::EcdsaSig,
    encrypt::{Decrypter, Encrypter},
    hash::hash,
    pkey::{PKey, Private, Public},
    rsa::Padding,
    sign::{RsaPssSaltlen, Signer, Verifier},
};
use rquickjs::{Ctx, Function, Object, Result};

use super::{
    super::Bytes, BAD_KEY, Failure, Outcome, digest_for, keys::field_size, read, reply, throw,
};

pub fn add<'js>(ctx: &Ctx<'js>, object: &Object<'js>) -> Result<()> {
    object.set(
        "sign",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>,
             scheme: String,
             hash: String,
             salt: u32,
             key: Bytes<'js>,
             data: Bytes<'js>| {
                let (key, data) = (read(&ctx, &key)?, read(&ctx, &data)?);
                reply(&ctx, sign(&scheme, &hash, salt, &key, &data))
            },
        )?,
    )?;
    object.set(
        "verify",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>,
             scheme: String,
             hash: String,
             salt: u32,
             key: Bytes<'js>,
             signature: Bytes<'js>,
             data: Bytes<'js>| {
                let (key, signature, data) = (
                    read(&ctx, &key)?,
                    read(&ctx, &signature)?,
                    read(&ctx, &data)?,
                );
                verify(&scheme, &hash, salt, &key, &signature, &data).map_err(|e| throw(&ctx, e))
            },
        )?,
    )?;
    object.set(
        "rsaOaep",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>,
             encrypting: bool,
             hash: String,
             label: Bytes<'js>,
             key: Bytes<'js>,
             data: Bytes<'js>| {
                let (label, key, data) =
                    (read(&ctx, &label)?, read(&ctx, &key)?, read(&ctx, &data)?);
                reply(&ctx, rsa_oaep(encrypting, &hash, &label, &key, &data))
            },
        )?,
    )?;
    object.set(
        "ecdh",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, private: Bytes<'js>, public: Bytes<'js>| {
                let (private, public) = (read(&ctx, &private)?, read(&ctx, &public)?);
                reply(&ctx, ecdh(&private, &public))
            },
        )?,
    )
}

fn private_key(der: &[u8]) -> Outcome<PKey<Private>> {
    PKey::private_key_from_pkcs8(der).map_err(|_| BAD_KEY)
}

fn public_key(der: &[u8]) -> Outcome<PKey<Public>> {
    PKey::public_key_from_der(der).map_err(|_| BAD_KEY)
}

fn salt_length(salt: u32) -> Outcome<RsaPssSaltlen> {
    // Negative numbers have their own meaning in OpenSSL, so this must not overflow.
    let salt =
        i32::try_from(salt).map_err(|_| Failure("OperationError", "saltLength is too large"))?;
    Ok(RsaPssSaltlen::custom(salt))
}

fn sign(scheme: &str, hash_name: &str, salt: u32, key: &[u8], data: &[u8]) -> Outcome {
    let (key, digest) = (private_key(key)?, digest_for(hash_name)?);
    if scheme == "ECDSA" {
        let ec = key.ec_key()?;
        let size = field_size(ec.group());
        let signature = EcdsaSig::sign(&hash(digest, data)?, &ec)?;
        return Ok([
            signature.r().to_vec_padded(size)?,
            signature.s().to_vec_padded(size)?,
        ]
        .concat());
    }
    let mut signer = Signer::new(digest, &key)?;
    if scheme == "RSA-PSS" {
        signer.set_rsa_padding(Padding::PKCS1_PSS)?;
        signer.set_rsa_pss_saltlen(salt_length(salt)?)?;
    }
    signer.update(data)?;
    Ok(signer.sign_to_vec()?)
}

fn verify(
    scheme: &str,
    hash_name: &str,
    salt: u32,
    key: &[u8],
    signature: &[u8],
    data: &[u8],
) -> Outcome<bool> {
    let (key, digest) = (public_key(key)?, digest_for(hash_name)?);
    if scheme == "ECDSA" {
        let ec = key.ec_key()?;
        let size = field_size(ec.group());
        if signature.len() != 2 * size as usize {
            return Ok(false);
        }
        let (r, s) = signature.split_at(size as usize);
        let parsed =
            EcdsaSig::from_private_components(BigNum::from_slice(r)?, BigNum::from_slice(s)?)?;
        // OpenSSL treats r or s outside the allowed range as an error, while to a script it is just
        // a bad signature.
        return Ok(parsed.verify(&hash(digest, data)?, &ec).unwrap_or(false));
    }
    let mut verifier = Verifier::new(digest, &key)?;
    if scheme == "RSA-PSS" {
        verifier.set_rsa_padding(Padding::PKCS1_PSS)?;
        verifier.set_rsa_pss_saltlen(salt_length(salt)?)?;
    }
    verifier.update(data)?;
    Ok(verifier.verify(signature).unwrap_or(false))
}

fn rsa_oaep(encrypting: bool, hash_name: &str, label: &[u8], key: &[u8], data: &[u8]) -> Outcome {
    let digest = digest_for(hash_name)?;
    // Encrypter and Decrypter are two different types that need exactly the same steps.
    macro_rules! run {
        ($kind:ident, $key:expr, $size:ident, $go:ident) => {{
            let key = $key;
            let mut engine = $kind::new(&key)?;
            engine.set_rsa_padding(Padding::PKCS1_OAEP)?;
            engine.set_rsa_oaep_md(digest)?;
            engine.set_rsa_mgf1_md(digest)?;
            if !label.is_empty() {
                engine.set_rsa_oaep_label(label)?;
            }
            let mut out = vec![0; engine.$size(data)?];
            let size = engine.$go(data, &mut out)?;
            out.truncate(size);
            Ok(out)
        }};
    }
    if encrypting {
        run!(Encrypter, public_key(key)?, encrypt_len, encrypt)
    } else {
        run!(Decrypter, private_key(key)?, decrypt_len, decrypt)
    }
}

fn ecdh(private: &[u8], public: &[u8]) -> Outcome {
    let (private, public) = (private_key(private)?, public_key(public)?);
    let mut deriver = Deriver::new(&private)?;
    deriver.set_peer(&public)?;
    Ok(deriver.derive_to_vec()?)
}
