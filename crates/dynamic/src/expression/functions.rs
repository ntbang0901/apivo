use std::{fmt, fmt::Write, ptr};

use base64::{
    Engine, alphabet,
    engine::{
        DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig,
        general_purpose::{STANDARD, URL_SAFE_NO_PAD},
    },
};
use openssl::{hash::MessageDigest, pkey::PKey, sign::Signer};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode, utf8_percent_encode};

use super::{Data, date};

type Run = fn(Data, &[String]) -> Result<Data, String>;

/// Một hàm dùng sau dấu `|`.
pub struct Function {
    pub name: &'static str,
    /// Những gì viết trong ngoặc, trống khi không nhận gì. Phần sau dấu `?` không bắt buộc.
    pub args: &'static str,
    /// Mô tả tiếng Việt, một câu ngắn.
    pub about: &'static str,
    pub(super) run: Run,
}

/// Mọi hàm, theo thứ tự hiện trong gợi ý.
pub static FUNCTIONS: &[Function] = &[
    function("base64", "", "Mã hóa Base64", |data, _| {
        Ok(Data::text(STANDARD.encode(data.bytes)))
    }),
    function(
        "base64Url",
        "",
        "Mã hóa Base64 dạng dùng trong URL, không có dấu =",
        |data, _| Ok(Data::text(URL_SAFE_NO_PAD.encode(data.bytes))),
    ),
    function("unbase64", "", "Giải mã Base64", |data, _| {
        decode_base64(&data.into_text()?).map(Data::bytes)
    }),
    function("hex", "", "Viết dạng hex", |data, _| {
        Ok(Data::text(hex(&data.bytes)))
    }),
    function("md5", "", "Băm MD5", |data, _| {
        digest(MessageDigest::md5(), &data)
    }),
    function("sha1", "", "Băm SHA-1", |data, _| {
        digest(MessageDigest::sha1(), &data)
    }),
    function("sha256", "", "Băm SHA-256", |data, _| {
        digest(MessageDigest::sha256(), &data)
    }),
    function("sha512", "", "Băm SHA-512", |data, _| {
        digest(MessageDigest::sha512(), &data)
    }),
    function(
        "hmacMd5",
        "khóa",
        "Ký HMAC-MD5 bằng một khóa",
        |data, args| hmac(MessageDigest::md5(), &data, args),
    ),
    function(
        "hmacSha1",
        "khóa",
        "Ký HMAC-SHA1 bằng một khóa",
        |data, args| hmac(MessageDigest::sha1(), &data, args),
    ),
    function(
        "hmacSha256",
        "khóa",
        "Ký HMAC-SHA256 bằng một khóa",
        |data, args| hmac(MessageDigest::sha256(), &data, args),
    ),
    function(
        "hmacSha512",
        "khóa",
        "Ký HMAC-SHA512 bằng một khóa",
        |data, args| hmac(MessageDigest::sha512(), &data, args),
    ),
    function("url", "", "Mã hóa để đặt vào URL", |data, _| {
        let text = data.into_text()?;
        Ok(Data::text(
            utf8_percent_encode(&text, COMPONENT).to_string(),
        ))
    }),
    function("unurl", "", "Giải mã chữ lấy từ URL", |data, _| {
        let text = data.into_text()?;
        Ok(Data::bytes(percent_decode(text.as_bytes()).collect()))
    }),
    function(
        "json",
        "",
        "Viết thành một chuỗi JSON, có cả dấu ngoặc kép",
        |data, _| {
            let text = data.into_text()?;
            Ok(Data::text(serde_json::Value::from(text).to_string()))
        },
    ),
    function("upper", "", "Đổi thành chữ hoa", |data, _| {
        Ok(Data::text(data.into_text()?.to_uppercase()))
    }),
    function("lower", "", "Đổi thành chữ thường", |data, _| {
        Ok(Data::text(data.into_text()?.to_lowercase()))
    }),
    function(
        "trim",
        "",
        "Bỏ khoảng trắng ở hai đầu",
        |data, _| Ok(Data::text(data.into_text()?.trim().to_owned())),
    ),
    function(
        "date",
        "'YYYY-MM-DD', 'UTC'?",
        "Viết thời điểm theo mẫu",
        |data, args| {
            let zone = args.get(1).map_or("", |zone| zone);
            date::format(&data.into_text()?, &args[0], zone).map(Data::text)
        },
    ),
];

/// Những ký tự `encodeURIComponent` để nguyên.
const COMPONENT: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'!')
    .remove(b'~')
    .remove(b'*')
    .remove(b'\'')
    .remove(b'(')
    .remove(b')');

const fn function(
    name: &'static str,
    args: &'static str,
    about: &'static str,
    run: Run,
) -> Function {
    Function {
        name,
        args,
        about,
        run,
    }
}

impl Function {
    pub fn named(name: &str) -> Option<&'static Self> {
        FUNCTIONS.iter().find(|function| function.name == name)
    }

    pub(super) fn takes(&self, count: usize) -> bool {
        let args = self.args.split(',').filter(|arg| !arg.is_empty());
        let (optional, needed): (Vec<_>, Vec<_>) = args.partition(|arg| arg.ends_with('?'));
        (needed.len()..=needed.len() + optional.len()).contains(&count)
    }
}

impl fmt::Debug for Function {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name)
    }
}

impl PartialEq for Function {
    fn eq(&self, other: &Self) -> bool {
        ptr::eq(self, other) || self.name == other.name
    }
}

impl Eq for Function {}

pub(super) fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

fn digest(kind: MessageDigest, data: &Data) -> Result<Data, String> {
    openssl::hash::hash(kind, &data.bytes)
        .map(|found| Data::digest(&found))
        .map_err(|error| error.to_string())
}

fn hmac(kind: MessageDigest, data: &Data, args: &[String]) -> Result<Data, String> {
    let sign = || {
        let key = PKey::hmac(args[0].as_bytes())?;
        let mut signer = Signer::new(kind, &key)?;
        signer.sign_oneshot_to_vec(&data.bytes)
    };
    if args[0].is_empty() {
        return Err("khóa đang trống".to_owned());
    }
    sign()
        .map(|found| Data::digest(&found))
        .map_err(|error: openssl::error::ErrorStack| error.to_string())
}

/// Nhận cả bảng chữ dùng cho URL, có hay không có dấu `=`, và bỏ khoảng trắng.
fn decode_base64(text: &str) -> Result<Vec<u8>, String> {
    const LENIENT: GeneralPurposeConfig = GeneralPurposeConfig::new()
        .with_decode_allow_trailing_bits(true)
        .with_decode_padding_mode(DecodePaddingMode::Indifferent);
    let plain: String = text
        .chars()
        .filter(|letter| !letter.is_whitespace())
        .map(|letter| match letter {
            '-' => '+',
            '_' => '/',
            letter => letter,
        })
        .collect();
    GeneralPurpose::new(&alphabet::STANDARD, LENIENT)
        .decode(plain.trim_end_matches('='))
        .map_err(|_| "giá trị không phải Base64".to_owned())
}
