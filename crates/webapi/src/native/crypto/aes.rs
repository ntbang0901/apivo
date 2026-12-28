//! AES in the CBC, CTR, GCM and KW modes.

use openssl::{
    aes::{AesKey, unwrap_key, wrap_key},
    symm::{Cipher, Crypter, Mode, decrypt, encrypt},
};
use rquickjs::{Ctx, Function, Object, Result};

use super::{super::Bytes, Failure, Outcome, read, reply};

const AES_BLOCK: usize = 16;

pub fn add<'js>(ctx: &Ctx<'js>, object: &Object<'js>) -> Result<()> {
    object.set(
        "aesCbc",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, encrypting: bool, key: Bytes<'js>, iv: Bytes<'js>, data: Bytes<'js>| {
                let (key, iv, data) = (read(&ctx, &key)?, read(&ctx, &iv)?, read(&ctx, &data)?);
                reply(&ctx, aes_cbc(encrypting, &key, &iv, &data))
            },
        )?,
    )?;
    object.set(
        "aesCtr",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, key: Bytes<'js>, counter: Bytes<'js>, bits: u32, data: Bytes<'js>| {
                let (key, counter, data) =
                    (read(&ctx, &key)?, read(&ctx, &counter)?, read(&ctx, &data)?);
                reply(&ctx, aes_ctr(&key, &counter, bits, &data))
            },
        )?,
    )?;
    object.set(
        "aesGcm",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>,
             encrypting: bool,
             key: Bytes<'js>,
             iv: Bytes<'js>,
             aad: Bytes<'js>,
             tag_bits: usize,
             data: Bytes<'js>| {
                let (key, iv) = (read(&ctx, &key)?, read(&ctx, &iv)?);
                let (aad, data) = (read(&ctx, &aad)?, read(&ctx, &data)?);
                reply(&ctx, aes_gcm(encrypting, &key, &iv, &aad, tag_bits, &data))
            },
        )?,
    )?;
    object.set(
        "aesKw",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, wrapping: bool, key: Bytes<'js>, data: Bytes<'js>| {
                let (key, data) = (read(&ctx, &key)?, read(&ctx, &data)?);
                reply(&ctx, aes_kw(wrapping, &key, &data))
            },
        )?,
    )
}

fn pick(key: &[u8], ciphers: [fn() -> Cipher; 3]) -> Outcome<Cipher> {
    match key.len() {
        16 => Ok(ciphers[0]()),
        24 => Ok(ciphers[1]()),
        32 => Ok(ciphers[2]()),
        _ => Err(Failure(
            "OperationError",
            "An AES key must be 128, 192 or 256 bits long",
        )),
    }
}

fn aes_cbc(encrypting: bool, key: &[u8], iv: &[u8], data: &[u8]) -> Outcome {
    if iv.len() != AES_BLOCK {
        return Err(Failure(
            "OperationError",
            "The AES-CBC iv must be 16 bytes long",
        ));
    }
    let cipher = pick(
        key,
        [
            Cipher::aes_128_cbc,
            Cipher::aes_192_cbc,
            Cipher::aes_256_cbc,
        ],
    )?;
    let run = if encrypting { encrypt } else { decrypt };
    Ok(run(cipher, key, Some(iv), data)?)
}

/// OpenSSL increments all 128 bits of the counter. Web Crypto only increments the last `bits` bits,
/// so a wrap to 0 has to be split into two passes.
fn aes_ctr(key: &[u8], counter: &[u8], bits: u32, data: &[u8]) -> Outcome {
    let Ok(start) = <[u8; AES_BLOCK]>::try_from(counter).map(u128::from_be_bytes) else {
        return Err(Failure(
            "OperationError",
            "The AES-CTR counter must be 16 bytes long",
        ));
    };
    if !(1..=128).contains(&bits) {
        return Err(Failure(
            "OperationError",
            "The AES-CTR length must be from 1 to 128",
        ));
    }
    let cipher = pick(
        key,
        [
            Cipher::aes_128_ctr,
            Cipher::aes_192_ctr,
            Cipher::aes_256_ctr,
        ],
    )?;
    let mask = u128::MAX >> (128 - bits);
    let blocks = data.len().div_ceil(AES_BLOCK) as u128;
    // Reusing a counter value leaks data, so the standard requires refusing.
    if blocks.saturating_sub(1) > mask {
        return Err(Failure(
            "OperationError",
            "The data is longer than the number of blocks the counter can count",
        ));
    }
    let before_wrap = (mask - (start & mask)).saturating_add(1);
    let split = usize::try_from(before_wrap.saturating_mul(AES_BLOCK as u128))
        .unwrap_or(usize::MAX)
        .min(data.len());
    let (first, second) = data.split_at(split);
    let mut out = encrypt(cipher, key, Some(counter), first)?;
    if !second.is_empty() {
        out.extend(encrypt(
            cipher,
            key,
            Some(&(start & !mask).to_be_bytes()),
            second,
        )?);
    }
    Ok(out)
}

fn aes_gcm(
    encrypting: bool,
    key: &[u8],
    iv: &[u8],
    aad: &[u8],
    tag_bits: usize,
    data: &[u8],
) -> Outcome {
    if ![32, 64, 96, 104, 112, 120, 128].contains(&tag_bits) {
        return Err(Failure(
            "OperationError",
            "The AES-GCM tagLength is invalid",
        ));
    }
    if iv.is_empty() {
        return Err(Failure(
            "OperationError",
            "The AES-GCM iv must not be empty",
        ));
    }
    let tag_size = tag_bits / 8;
    let (mode, input, tag) = if encrypting {
        (Mode::Encrypt, data, None)
    } else {
        let Some((input, tag)) = data.len().checked_sub(tag_size).map(|at| data.split_at(at))
        else {
            return Err(Failure(
                "OperationError",
                "The data is shorter than the AES-GCM authentication tag",
            ));
        };
        (Mode::Decrypt, input, Some(tag))
    };
    let cipher = pick(
        key,
        [
            Cipher::aes_128_gcm,
            Cipher::aes_192_gcm,
            Cipher::aes_256_gcm,
        ],
    )?;
    let mut crypter = Crypter::new(cipher, mode, key, Some(iv))?;
    crypter.aad_update(aad)?;
    let mut out = vec![0; input.len() + AES_BLOCK];
    let mut size = crypter.update(input, &mut out)?;
    if let Some(tag) = tag {
        crypter.set_tag(tag)?;
    }
    size += crypter.finalize(&mut out[size..])?;
    out.truncate(size);
    if encrypting {
        let mut tag = vec![0; tag_size];
        crypter.get_tag(&mut tag)?;
        out.append(&mut tag);
    }
    Ok(out)
}

/// RFC 3394.
fn aes_kw(wrapping: bool, key: &[u8], data: &[u8]) -> Outcome {
    let minimum = if wrapping { 16 } else { 24 };
    if !data.len().is_multiple_of(8) || data.len() < minimum {
        return Err(Failure(
            "OperationError",
            "AES-KW only wraps data of at least 16 bytes that is a multiple of 8",
        ));
    }
    let failed = Failure("OperationError", "AES-KW could not unwrap the key");
    let (made, size) = if wrapping {
        (AesKey::new_encrypt(key), data.len() + 8)
    } else {
        (AesKey::new_decrypt(key), data.len() - 8)
    };
    let Ok(key) = made else { return Err(failed) };
    let mut out = vec![0; size];
    let run = if wrapping { wrap_key } else { unwrap_key };
    match run(&key, None, &mut out, data) {
        Ok(_) => Ok(out),
        Err(_) => Err(failed),
    }
}
