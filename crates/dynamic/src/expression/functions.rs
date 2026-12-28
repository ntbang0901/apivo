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

/// A function used after `|`.
pub struct Function {
    pub name: &'static str,
    /// What goes in the parentheses, empty when it takes nothing. A part after `?` is optional.
    pub args: &'static str,
    /// A short English description.
    pub about: &'static str,
    pub(super) run: Run,
}

/// Every function, in the order shown in suggestions.
pub static FUNCTIONS: &[Function] = &[
    function("base64", "", "Encode as Base64", |data, _| {
        Ok(Data::text(STANDARD.encode(data.bytes)))
    }),
    function(
        "base64Url",
        "",
        "Encode as URL-safe Base64, without =",
        |data, _| Ok(Data::text(URL_SAFE_NO_PAD.encode(data.bytes))),
    ),
    function("unbase64", "", "Decode Base64", |data, _| {
        decode_base64(&data.into_text()?).map(Data::bytes)
    }),
    function("hex", "", "Write as hex", |data, _| {
        Ok(Data::text(hex(&data.bytes)))
    }),
    function("md5", "", "MD5 hash", |data, _| {
        digest(MessageDigest::md5(), &data)
    }),
    function("sha1", "", "SHA-1 hash", |data, _| {
        digest(MessageDigest::sha1(), &data)
    }),
    function("sha256", "", "SHA-256 hash", |data, _| {
        digest(MessageDigest::sha256(), &data)
    }),
    function("sha512", "", "SHA-512 hash", |data, _| {
        digest(MessageDigest::sha512(), &data)
    }),
    function(
        "hmacMd5",
        "key",
        "Sign with HMAC-MD5 and a key",
        |data, args| hmac(MessageDigest::md5(), &data, args),
    ),
    function(
        "hmacSha1",
        "key",
        "Sign with HMAC-SHA1 and a key",
        |data, args| hmac(MessageDigest::sha1(), &data, args),
    ),
    function(
        "hmacSha256",
        "key",
        "Sign with HMAC-SHA256 and a key",
        |data, args| hmac(MessageDigest::sha256(), &data, args),
    ),
    function(
        "hmacSha512",
        "key",
        "Sign with HMAC-SHA512 and a key",
        |data, args| hmac(MessageDigest::sha512(), &data, args),
    ),
    function("url", "", "Encode for use in a URL", |data, _| {
        let text = data.into_text()?;
        Ok(Data::text(
            utf8_percent_encode(&text, COMPONENT).to_string(),
        ))
    }),
    function("unurl", "", "Decode text taken from a URL", |data, _| {
        let text = data.into_text()?;
        Ok(Data::bytes(percent_decode(text.as_bytes()).collect()))
    }),
    function(
        "json",
        "",
        "Write as a JSON string, with the double quotes",
        |data, _| {
            let text = data.into_text()?;
            Ok(Data::text(serde_json::Value::from(text).to_string()))
        },
    ),
    function("upper", "", "Convert to uppercase", |data, _| {
        Ok(Data::text(data.into_text()?.to_uppercase()))
    }),
    function("lower", "", "Convert to lowercase", |data, _| {
        Ok(Data::text(data.into_text()?.to_lowercase()))
    }),
    function("trim", "", "Trim whitespace at both ends", |data, _| {
        Ok(Data::text(data.into_text()?.trim().to_owned()))
    }),
    function(
        "date",
        "'YYYY-MM-DD', 'UTC'?",
        "Format a time with a pattern",
        |data, args| {
            let zone = args.get(1).map_or("", |zone| zone);
            date::format(&data.into_text()?, &args[0], zone).map(Data::text)
        },
    ),
];

/// The characters `encodeURIComponent` leaves alone.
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
        return Err("the key is empty".to_owned());
    }
    sign()
        .map(|found| Data::digest(&found))
        .map_err(|error: openssl::error::ErrorStack| error.to_string())
}

/// Also accepts the URL alphabet, with or without `=`, and ignores whitespace.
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
        .map_err(|_| "the value is not Base64".to_owned())
}
