//! Mật mã cho `crypto.subtle`, dùng OpenSSL. Mọi hàm ở đây không giữ trạng thái: khóa được đưa vào ở mỗi lần gọi.

use openssl::{error::ErrorStack, hash::MessageDigest};
use rquickjs::{Ctx, Exception, Function, Object, Result};

use super::{Bytes, read, write};

mod aes;
mod hashing;
pub mod keys;
mod signature;

/// Tên và nội dung của `DOMException` mà script sẽ nhận được.
#[derive(Debug, PartialEq)]
struct Failure(&'static str, &'static str);

impl From<ErrorStack> for Failure {
    /// Bỏ chi tiết của OpenSSL: Web Crypto cố ý không nói vì sao giải mã hỏng, để không giúp kẻ dò khóa.
    fn from(_: ErrorStack) -> Self {
        Self("OperationError", "Phép tính mật mã không thực hiện được")
    }
}

type Outcome<T = Vec<u8>> = std::result::Result<T, Failure>;

const BAD_KEY: Failure = Failure("DataError", "Dữ liệu khóa không hợp lệ");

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
        _ => Err(Failure("NotSupportedError", "Không hỗ trợ hàm băm này")),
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
                // memcmp::eq dừng chương trình khi hai bên khác độ dài.
                Ok(a.len() == b.len() && openssl::memcmp::eq(&a, &b))
            },
        )?,
    )?;
    aes::add(ctx, &object)?;
    hashing::add(ctx, &object)?;
    signature::add(ctx, &object)?;
    Ok(object)
}

/// Chỗ chứa kết quả dài theo ý script. Vùng nhớ này nằm ngoài giới hạn bộ nhớ của script nên phải tự chặn.
fn room(size: usize) -> Outcome {
    const MAX: usize = 16 * 1024 * 1024;
    if size > MAX {
        return Err(Failure(
            "OperationError",
            "Không lấy được hơn 16 MB trong một lần",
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
