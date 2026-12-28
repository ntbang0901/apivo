//! Cryptography for `crypto.subtle`, using OpenSSL. Nothing here keeps state: the key is passed in
//! on every call.

use openssl::{error::ErrorStack, hash::MessageDigest};
use rquickjs::{Ctx, Exception, Function, Object, Result};

use super::{Bytes, read, write};

mod aes;
mod hashing;
pub mod keys;
mod signature;

/// Name and message of the `DOMException` the script receives.
#[derive(Debug, PartialEq)]
struct Failure(&'static str, &'static str);

impl From<ErrorStack> for Failure {
    /// OpenSSL's details are dropped: Web Crypto deliberately does not say why decryption failed,
    /// so as not to help someone probing keys.
    fn from(_: ErrorStack) -> Self {
        Self(
            "OperationError",
            "The cryptographic operation could not be performed",
        )
    }
}

type Outcome<T = Vec<u8>> = std::result::Result<T, Failure>;

const BAD_KEY: Failure = Failure("DataError", "The key data is invalid");

fn throw(ctx: &Ctx<'_>, Failure(name, message): Failure) -> rquickjs::Error {
    Exception::throw_dom(ctx, name, message)
}

fn reply<'js>(ctx: &Ctx<'js>, outcome: Outcome) -> Result<Bytes<'js>> {
    match outcome {
        Ok(bytes) => write(ctx, &bytes),
        Err(failure) => Err(throw(ctx, failure)),
    }
}

fn digest_for(name: &str) -> Outcome<MessageDigest> {
    match name {
        "SHA-1" => Ok(MessageDigest::sha1()),
        "SHA-256" => Ok(MessageDigest::sha256()),
        "SHA-384" => Ok(MessageDigest::sha384()),
        "SHA-512" => Ok(MessageDigest::sha512()),
        _ => Err(Failure(
            "NotSupportedError",
            "This hash function is not supported",
        )),
    }
}

pub fn functions<'js>(ctx: &Ctx<'js>) -> Result<Object<'js>> {
    let object = Object::new(ctx.clone())?;
    object.set("randomBytes", Function::new(ctx.clone(), random_bytes)?)?;
    object.set(
        "same",
        Function::new(
            ctx.clone(),
            |ctx: Ctx<'js>, a: Bytes<'js>, b: Bytes<'js>| -> Result<bool> {
                let (a, b) = (read(&ctx, &a)?, read(&ctx, &b)?);
                // memcmp::eq aborts the program when the two sides differ in length.
                Ok(a.len() == b.len() && openssl::memcmp::eq(&a, &b))
            },
        )?,
    )?;
    aes::add(ctx, &object)?;
    hashing::add(ctx, &object)?;
    signature::add(ctx, &object)?;
    Ok(object)
}

/// Buffer for output of a length the script chooses. It lies outside the script's memory limit, so
/// it has to be capped here.
fn room(size: usize) -> Outcome {
    const MAX: usize = 16 * 1024 * 1024;
    if size > MAX {
        return Err(Failure(
            "OperationError",
            "No more than 16 MB can be taken at once",
        ));
    }
    Ok(vec![0; size])
}

fn random_bytes<'js>(ctx: Ctx<'js>, size: usize) -> Result<Bytes<'js>> {
    let made = room(size).and_then(|mut bytes| {
        openssl::rand::rand_bytes(&mut bytes)?;
        Ok(bytes)
    });
    reply(&ctx, made)
}
