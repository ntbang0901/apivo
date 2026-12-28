//! The three NTLM messages of MS-NLMP, NTLMv2 only.

use openssl::hash::MessageDigest;

use crate::{AuthError, crypto::hmac, md4::md4};

const SIGNATURE: &[u8; 8] = b"NTLMSSP\0";
/// The Windows version declared to the server. A value known to work with IIS.
const VERSION: [u8; 8] = [5, 1, 0x28, 0x0a, 0, 0, 0, 0x0f];
const NEGOTIATE_FLAGS: u32 = 0xa208_a207;
const AUTHENTICATE_FLAGS: u32 = 0xa288_8204;
const FLAG_UNICODE: u32 = 0x0000_0001;
const FLAG_DOMAIN_SUPPLIED: u32 = 0x0000_1000;

pub struct Identity {
    pub username: String,
    pub password: String,
    /// Uppercased.
    pub domain: String,
    /// Uppercased.
    pub workstation: String,
}

/// The part needed from the second message, sent by the server.
#[derive(Debug, PartialEq, Eq)]
pub struct ServerChallenge {
    nonce: [u8; 8],
    unicode: bool,
    target_info: Vec<u8>,
}

/// Uppercases character by character as Windows does. `str::to_uppercase` turns `ß` into `SS`, which breaks the key.
pub fn upper(text: &str) -> String {
    text.chars()
        .map(|letter| {
            let mut upper = letter.to_uppercase();
            match (upper.next(), upper.next()) {
                (Some(single), None) => single,
                _ => letter,
            }
        })
        .collect()
}

fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

/// The length twice, then the offset of a field.
fn field(message: &mut Vec<u8>, data: &[u8], offset: usize) {
    let length = (data.len() as u16).to_le_bytes();
    message.extend(length);
    message.extend(length);
    message.extend((offset as u32).to_le_bytes());
}

pub fn negotiate(identity: &Identity) -> Vec<u8> {
    const HEADER: usize = 40;
    // This message can only carry the old code page, so accented names are left for the third message.
    let ascii = |text: &str| {
        if text.is_ascii() {
            text.as_bytes().to_vec()
        } else {
            vec![]
        }
    };
    let (domain, workstation) = (ascii(&identity.domain), ascii(&identity.workstation));
    let supplied = if domain.is_empty() {
        0
    } else {
        FLAG_DOMAIN_SUPPLIED
    };
    let mut message = SIGNATURE.to_vec();
    message.extend(1u32.to_le_bytes());
    message.extend((NEGOTIATE_FLAGS | supplied).to_le_bytes());
    field(&mut message, &domain, HEADER + workstation.len());
    field(&mut message, &workstation, HEADER);
    message.extend(VERSION);
    message.extend(workstation);
    message.extend(domain);
    message
}

impl ServerChallenge {
    pub fn parse(message: &[u8]) -> Result<Self, AuthError> {
        Self::read(message)
            .ok_or_else(|| AuthError::Invalid("the server sent an unreadable NTLM message".into()))
    }

    fn read(message: &[u8]) -> Option<Self> {
        let number = |at: usize| {
            Some(u32::from_le_bytes(
                message.get(at..at + 4)?.try_into().ok()?,
            ))
        };
        if !message.starts_with(SIGNATURE) || number(8)? != 2 {
            return None;
        }
        // Old servers stop right after the nonce, without target info.
        let target_info = match (number(40), number(44)) {
            (Some(lengths), Some(offset)) => {
                let (length, offset) = (lengths as u16 as usize, offset as usize);
                message.get(offset..offset.checked_add(length)?)?.to_vec()
            }
            _ => vec![],
        };
        Some(Self {
            nonce: message.get(24..32)?.try_into().ok()?,
            unicode: number(20)? & FLAG_UNICODE != 0,
            target_info,
        })
    }
}

/// `NTOWFv2`: the key derived from the password, the uppercased username and the domain (MS-NLMP 3.3.2).
fn response_key(identity: &Identity) -> Result<Vec<u8>, AuthError> {
    let owner = format!("{}{}", upper(&identity.username), identity.domain);
    let password = md4(&utf16(&identity.password));
    hmac(MessageDigest::md5(), &password, &utf16(&owner))
}

/// The LMv2 and NTLMv2 responses. `file_time` is in 100 nanosecond units since 1601.
fn responses(
    key: &[u8],
    challenge: &ServerChallenge,
    file_time: u64,
    client_nonce: &[u8; 8],
) -> Result<(Vec<u8>, Vec<u8>), AuthError> {
    let prove = |data: &[u8]| {
        let text = [&challenge.nonce, data].concat();
        Ok::<_, AuthError>([hmac(MessageDigest::md5(), key, &text)?, data.to_vec()].concat())
    };
    let mut proof = vec![1, 1, 0, 0, 0, 0, 0, 0];
    proof.extend(file_time.to_le_bytes());
    proof.extend(client_nonce);
    proof.extend([0; 4]);
    proof.extend(&challenge.target_info);
    proof.extend([0; 4]);
    Ok((prove(client_nonce)?, prove(&proof)?))
}

pub fn authenticate(
    identity: &Identity,
    challenge: &ServerChallenge,
    file_time: u64,
    client_nonce: &[u8; 8],
) -> Result<Vec<u8>, AuthError> {
    const HEADER: usize = 72;
    let key = response_key(identity)?;
    let (lm, nt) = responses(&key, challenge, file_time, client_nonce)?;
    let text = |text: &str| match challenge.unicode {
        true => utf16(text),
        false => text
            .chars()
            .map(|c| if c.is_ascii() { c as u8 } else { b'?' })
            .collect(),
    };
    let names = [&identity.domain, &identity.username, &identity.workstation].map(|n| text(n));
    let names_end = HEADER + names.iter().map(Vec::len).sum::<usize>();

    let mut message = SIGNATURE.to_vec();
    message.extend(3u32.to_le_bytes());
    field(&mut message, &lm, names_end);
    field(&mut message, &nt, names_end + lm.len());
    let mut offset = HEADER;
    for name in &names {
        field(&mut message, name, offset);
        offset += name.len();
    }
    // No session key.
    field(&mut message, &[], names_end + lm.len() + nt.len());
    let unicode = if challenge.unicode { FLAG_UNICODE } else { 0 };
    message.extend((AUTHENTICATE_FLAGS | unicode).to_le_bytes());
    message.extend(VERSION);
    message.extend(names.concat());
    message.extend(lm);
    message.extend(nt);
    Ok(message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::hex;

    fn bytes(text: &str) -> Vec<u8> {
        (0..text.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(&text[at..at + 2], 16).unwrap())
            .collect()
    }

    /// The common data of MS-NLMP 4.2.1 and 4.2.4.
    fn example() -> (Identity, ServerChallenge) {
        let sample = include_str!("../tests/fixtures/ms-nlmp-4.2.json");
        let sample: serde_json::Value = serde_json::from_str(sample).unwrap();
        let text = |name: &str| sample[name].as_str().unwrap().to_string();
        let identity = Identity {
            username: text("username"),
            password: text("password"),
            domain: text("domain"),
            workstation: text("workstation"),
        };
        let challenge = ServerChallenge {
            nonce: [0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef],
            unicode: true,
            target_info: bytes(
                "02000c0044006f006d00610069006e0001000c0053006500720076006500720000000000",
            ),
        };
        (identity, challenge)
    }

    #[test]
    fn ms_nlmp_4_2_4_ntlm_v2() {
        let (identity, challenge) = example();
        let key = response_key(&identity).unwrap();
        assert_eq!(hex(&key), "0c868a403bfd7a93a3001ef22ef02e3f");
        let (lm, nt) = responses(&key, &challenge, 0, &[0xaa; 8]).unwrap();
        assert_eq!(hex(&lm), "86c35097ac9cec102554764a57cccc19aaaaaaaaaaaaaaaa");
        assert_eq!(hex(&nt[..16]), "68cd0ab851e51c96aabc927bebef6a1c");
        assert_eq!(
            hex(&nt[16..]),
            "01010000000000000000000000000000aaaaaaaaaaaaaaaa0000000002000c00\
             44006f006d00610069006e0001000c005300650072007600650072000000000000000000"
        );
    }

    /// The second message as printed in MS-NLMP 4.2.4.3.
    #[test]
    fn ms_nlmp_4_2_4_reads_server_challenge() {
        let message = bytes(
            "4e544c4d53535000020000000c000c003800000033828ae20123456789abcdef\
             00000000000000002400240044000000060070170000000f5300650072007600\
             6500720002000c0044006f006d00610069006e0001000c005300650072007600\
             6500720000000000",
        );
        assert_eq!(ServerChallenge::parse(&message).unwrap(), example().1);
    }

    #[test]
    fn broken_server_messages_are_errors_not_panics() {
        let mut whole = [
            &SIGNATURE[..],
            &[2, 0, 0, 0],
            &[0; 8],
            &[1, 0, 0, 0],
            &[7; 8],
            &[0; 8],
        ]
        .concat();
        whole.extend([4, 0, 4, 0, 48, 0, 0, 0, 9, 9, 9, 9]);
        assert_eq!(ServerChallenge::parse(&whole).unwrap().target_info, [9; 4]);
        for length in (0..32).chain(49..52) {
            assert!(
                ServerChallenge::parse(&whole[..length]).is_err(),
                "{length}"
            );
        }
        for offset in [49, u32::MAX] {
            let mut wrong = whole.clone();
            wrong[44..48].copy_from_slice(&offset.to_le_bytes());
            assert!(ServerChallenge::parse(&wrong).is_err());
        }
        whole[8] = 3;
        assert!(ServerChallenge::parse(&whole).is_err());
    }

    #[test]
    fn upper_keeps_letters_without_single_upper_case() {
        assert_eq!(upper("đặng.straße"), "ĐẶNG.STRAßE");
    }
}
