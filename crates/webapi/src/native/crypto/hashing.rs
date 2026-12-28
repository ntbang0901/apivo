//! Hashing, HMAC, and the two key derivations built on them.

use openssl::{
    hash::hash,
    kdf::HkdfMode,
    md::{Md, MdRef},
    pkcs5::pbkdf2_hmac,
    pkey::PKey,
    sign::Signer,
};
use rquickjs::{Ctx, Function, Object, Result};

use super::{super::Bytes, Failure, Outcome, digest_for, read, reply, room};

pub fn add<'js>(ctx: &Ctx<'js>, object: &Object<'js>) -> Result<()> {
    object.set(
        "digest",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, name: String, data: Bytes<'js>| {
                let data = read(&ctx, &data)?;
                reply(
                    &ctx,
                    digest_for(&name).and_then(|md| Ok(hash(md, &data)?.to_vec())),
                )
            },
        )?,
    )?;
    object.set(
        "hmac",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, name: String, key: Bytes<'js>, data: Bytes<'js>| {
                let (key, data) = (read(&ctx, &key)?, read(&ctx, &data)?);
                reply(&ctx, hmac(&name, &key, &data))
            },
        )?,
    )?;
    object.set(
        "pbkdf2",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>,
             name: String,
             secret: Bytes<'js>,
             salt: Bytes<'js>,
             iterations: usize,
             size: usize| {
                let (secret, salt) = (read(&ctx, &secret)?, read(&ctx, &salt)?);
                reply(&ctx, pbkdf2(&name, &secret, &salt, iterations, size))
            },
        )?,
    )?;
    object.set(
        "hkdf",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>,
             name: String,
             secret: Bytes<'js>,
             salt: Bytes<'js>,
             info: Bytes<'js>,
             size: usize| {
                let (secret, salt, info) =
                    (read(&ctx, &secret)?, read(&ctx, &salt)?, read(&ctx, &info)?);
                reply(&ctx, hkdf(&name, &secret, &salt, &info, size))
            },
        )?,
    )
}

fn hmac(name: &str, key: &[u8], data: &[u8]) -> Outcome {
    let key = PKey::hmac(key)?;
    let mut signer = Signer::new(digest_for(name)?, &key)?;
    signer.update(data)?;
    Ok(signer.sign_to_vec()?)
}

fn pbkdf2(name: &str, secret: &[u8], salt: &[u8], iterations: usize, size: usize) -> Outcome {
    // With a number beyond i32 the openssl crate panics instead of returning an error.
    if iterations == 0 || i32::try_from(iterations).is_err() {
        return Err(Failure(
            "OperationError",
            "PBKDF2 iterations must be from 1 to 2147483647",
        ));
    }
    let digest = digest_for(name)?;
    let mut out = room(size)?;
    if size > 0 {
        pbkdf2_hmac(secret, salt, iterations, digest, &mut out)?;
    }
    Ok(out)
}

/// RFC 5869.
fn hkdf(name: &str, secret: &[u8], salt: &[u8], info: &[u8], size: usize) -> Outcome {
    let digest: &MdRef = match name {
        "SHA-1" => Md::sha1(),
        "SHA-256" => Md::sha256(),
        "SHA-384" => Md::sha384(),
        _ => Md::sha512(),
    };
    if size > 255 * digest.size() {
        return Err(Failure(
            "OperationError",
            "HKDF cannot derive that many bytes",
        ));
    }
    let mut out = vec![0; size];
    if size > 0 {
        let mode = HkdfMode::ExtractAndExpand;
        openssl::kdf::hkdf(digest, secret, Some(salt), Some(info), mode, None, &mut out)?;
    }
    Ok(out)
}
