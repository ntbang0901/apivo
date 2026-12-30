//! Two-factor sign-in: a 30-second code from an authenticator app (RFC 6238), and single-use
//! recovery codes for when that app is gone.

use apivo_access::Caller;
use apivo_local::Key;
use axum::http::Method;
use openssl::{hash::MessageDigest, pkey::PKey, sign::Signer};
use rusqlite::{Connection, OptionalExtension, params};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};

use super::{attempts::Guess, session::check_own};
use crate::{
    audit,
    door::{Call, Endpoint, error::Trouble},
    random,
};

const STEP: i64 = 30 * 1000;
const DIGITS: usize = 6;
const SECRET: usize = 20;
const RECOVERY_CODES: i64 = 10;
/// No letters that read like digits, as the app's other recovery codes.
const LETTERS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const BASE32: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

#[derive(Deserialize, JsonSchema)]
pub struct Nothing {}

#[derive(Deserialize, JsonSchema)]
pub struct Code {
    code: String,
}

#[derive(Deserialize, JsonSchema)]
pub struct Proof {
    password: String,
    code: String,
}

/// What an authenticator app needs. Shown once, while turning it on.
#[derive(Serialize, JsonSchema)]
pub struct Setup {
    secret: String,
    uri: String,
}

/// Shown once; the server keeps only their digests.
#[derive(Serialize, JsonSchema)]
pub struct RecoveryCodes {
    codes: Vec<String>,
}

#[derive(Serialize, JsonSchema)]
pub struct Done {}

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        Endpoint::session(
            Method::POST,
            "/api/v1/me/second-factor/start",
            "Start turning on two-factor sign-in",
            start,
        ),
        Endpoint::session(
            Method::POST,
            "/api/v1/me/second-factor/confirm",
            "Finish turning on two-factor sign-in",
            confirm,
        ),
        Endpoint::session(
            Method::POST,
            "/api/v1/me/second-factor/off",
            "Turn off two-factor sign-in",
            off,
        ),
        Endpoint::session(
            Method::POST,
            "/api/v1/me/recovery-codes",
            "Make new recovery codes",
            renew,
        ),
    ]
}

async fn start(call: Call, _: Caller, _: Nothing) -> Result<Setup, Trouble> {
    call.session_only()?;
    call.confirmed()?;
    let key = call.app.key.clone();
    call.write(move |tx, _, who| {
        if is_on(tx.db, &who.account)? {
            return Err(Trouble::conflict(
                "two-factor sign-in is already on; turn it off first",
            ));
        }
        let secret = base32(&random::bytes::<SECRET>()?);
        let sealed = key
            .seal(&place(&who.account), &secret)
            .map_err(|error| Trouble::Internal(error.to_string()))?;
        tx.db.execute(
            "INSERT OR REPLACE INTO second_factor (account, kind, id, sealed)
             VALUES (?1, 'totp', 0, ?2)",
            params![who.account, sealed],
        )?;
        let login: String = tx.db.query_row(
            "SELECT login FROM account WHERE id = ?1",
            [&who.account],
            |r| r.get(0),
        )?;
        let uri = format!(
            "otpauth://totp/apivo:{}?secret={secret}&issuer=apivo",
            encode(&login)
        );
        Ok(Setup { secret, uri })
    })
    .await
}

async fn confirm(call: Call, _: Caller, asked: Code) -> Result<RecoveryCodes, Trouble> {
    call.session_only()?;
    call.confirmed()?;
    let key = call.app.key.clone();
    let ip = call.ip.to_string();
    call.write(move |tx, _, who| {
        if is_on(tx.db, &who.account)? {
            return Err(Trouble::conflict("two-factor sign-in is already on"));
        }
        if !accept_totp(tx.db, &key, &who.account, &asked.code, tx.now)? {
            return Err(Trouble::invalid_field("code", "wrong two-factor code"));
        }
        tx.db.execute(
            "UPDATE second_factor SET on_at = ?2 WHERE account = ?1 AND kind = 'totp'",
            params![who.account, tx.now],
        )?;
        let codes = new_codes(tx.db, &who.account)?;
        note(tx.db, tx.now, who, &ip, "twoFactor.on")?;
        Ok(RecoveryCodes { codes })
    })
    .await
}

async fn off(call: Call, _: Caller, asked: Proof) -> Result<Done, Trouble> {
    let login = proven(&call, asked.password).await?;
    let (key, app, ip) = (call.app.key.clone(), call.app.clone(), call.ip);
    let done = call
        .write(move |tx, _, who| {
            if !accept(tx.db, &key, &who.account, &asked.code, tx.now)? {
                return Err(Trouble::wrong_code());
            }
            remove(tx.db, &who.account)?;
            note(tx.db, tx.now, who, &ip.to_string(), "twoFactor.off")?;
            Ok(Done {})
        })
        .await;
    match &done {
        Ok(_) => app.attempts.succeeded(Guess::Code(&login), ip),
        Err(_) => app
            .attempts
            .failed(Guess::Code(&login), ip, app.clock.now()),
    }
    done
}

async fn renew(call: Call, _: Caller, asked: Proof) -> Result<RecoveryCodes, Trouble> {
    let login = proven(&call, asked.password).await?;
    let (key, app, ip) = (call.app.key.clone(), call.app.clone(), call.ip);
    let done = call
        .write(move |tx, _, who| {
            if !accept(tx.db, &key, &who.account, &asked.code, tx.now)? {
                return Err(Trouble::wrong_code());
            }
            let codes = new_codes(tx.db, &who.account)?;
            note(tx.db, tx.now, who, &ip.to_string(), "twoFactor.codes")?;
            Ok(RecoveryCodes { codes })
        })
        .await;
    match &done {
        Ok(_) => app.attempts.succeeded(Guess::Code(&login), ip),
        Err(_) => app
            .attempts
            .failed(Guess::Code(&login), ip, app.clock.now()),
    }
    done
}

/// The password again, then one counted try at the code that follows.
async fn proven(call: &Call, password: String) -> Result<String, Trouble> {
    call.session_only()?;
    let login = check_own(call, "password", password).await?;
    call.app
        .attempts
        .start(Guess::Code(&login), call.ip, call.app.clock.now())
        .map_err(Trouble::too_many)?;
    Ok(login)
}

fn note(db: &Connection, now: i64, who: &Caller, ip: &str, act: &str) -> Result<(), Trouble> {
    audit::write(
        db,
        now,
        &audit::Entry {
            team: super::team_of(db, &who.account)?.as_deref(),
            actor: Some(&who.account),
            credential: Some(&who.credential),
            ip: Some(ip),
            act,
            place: &format!("account:{}", who.account),
            detail: json!({}),
            ..audit::Entry::default()
        },
    )
}

pub fn is_on(db: &Connection, account: &str) -> rusqlite::Result<bool> {
    db.query_row(
        "SELECT EXISTS (SELECT 1 FROM second_factor
                        WHERE account = ?1 AND kind = 'totp' AND on_at IS NOT NULL)",
        [account],
        |r| r.get(0),
    )
}

pub fn recovery_left(db: &Connection, account: &str) -> rusqlite::Result<u32> {
    db.query_row(
        "SELECT count(*) FROM second_factor
         WHERE account = ?1 AND kind = 'recovery' AND used_at IS NULL",
        [account],
        |r| r.get(0),
    )
}

/// Turns it off and forgets the recovery codes. `false` when there was nothing to turn off.
pub fn remove(db: &Connection, account: &str) -> rusqlite::Result<bool> {
    Ok(db.execute("DELETE FROM second_factor WHERE account = ?1", [account])? > 0)
}

/// Takes a code from the authenticator app or a recovery code, spending it: neither works twice.
pub fn accept(
    db: &Connection,
    key: &Key,
    account: &str,
    typed: &str,
    now: i64,
) -> Result<bool, Trouble> {
    let typed = normal(typed);
    if typed.len() == DIGITS {
        return accept_totp(db, key, account, &typed, now);
    }
    let digest: [u8; 32] = Sha256::digest(typed.as_bytes()).into();
    let spent = db.execute(
        "UPDATE second_factor SET used_at = ?3
         WHERE account = ?1 AND kind = 'recovery' AND sealed = ?2 AND used_at IS NULL",
        params![account, digest, now],
    )?;
    if spent > 0 {
        audit::write(
            db,
            now,
            &audit::Entry {
                team: super::team_of(db, account)?.as_deref(),
                actor: Some(account),
                act: "twoFactor.recovery",
                place: &format!("account:{account}"),
                ..audit::Entry::default()
            },
        )?;
    }
    Ok(spent > 0)
}

fn accept_totp(
    db: &Connection,
    key: &Key,
    account: &str,
    typed: &str,
    now: i64,
) -> Result<bool, Trouble> {
    let kept: Option<(Vec<u8>, Option<i64>)> = db
        .query_row(
            "SELECT sealed, last_step FROM second_factor WHERE account = ?1 AND kind = 'totp'",
            [account],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((sealed, last)) = kept else {
        return Ok(false);
    };
    let secret = key
        .open(&place(account), &sealed)
        .map_err(|error| Trouble::Internal(error.to_string()))?;
    let secret = unbase32(&secret).ok_or_else(|| Trouble::Internal("damaged secret".into()))?;
    let typed = normal(typed);
    let current = now / STEP;
    // One step either way allows for a phone whose clock is off; a step already used is refused,
    // so a code someone saw typed is of no use.
    for step in current - 1..=current + 1 {
        if last.is_some_and(|last| step <= last) {
            continue;
        }
        if totp(&secret, step)? == typed {
            db.execute(
                "UPDATE second_factor SET last_step = ?2 WHERE account = ?1 AND kind = 'totp'",
                params![account, step],
            )?;
            return Ok(true);
        }
    }
    Ok(false)
}

fn new_codes(db: &Connection, account: &str) -> Result<Vec<String>, Trouble> {
    db.execute(
        "DELETE FROM second_factor WHERE account = ?1 AND kind = 'recovery'",
        [account],
    )?;
    let mut codes = vec![];
    for id in 1..=RECOVERY_CODES {
        let letters: String = random::bytes::<16>()?
            .iter()
            .map(|byte| char::from(LETTERS[usize::from(byte % 32)]))
            .collect();
        let digest: [u8; 32] = Sha256::digest(letters.as_bytes()).into();
        db.execute(
            "INSERT INTO second_factor (account, kind, id, sealed) VALUES (?1, 'recovery', ?2, ?3)",
            params![account, id, digest],
        )?;
        let grouped: Vec<&str> = (0..4).map(|n| &letters[n * 4..n * 4 + 4]).collect();
        codes.push(grouped.join("-"));
    }
    Ok(codes)
}

/// As typed: spaces and dashes left out, any case, O for 0 and I or L for 1.
fn normal(typed: &str) -> String {
    typed
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|letter| match letter.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            letter => letter,
        })
        .collect()
}

fn place(account: &str) -> String {
    format!("totp/{account}")
}

fn totp(secret: &[u8], step: i64) -> Result<String, Trouble> {
    let failed = |error: openssl::error::ErrorStack| Trouble::Internal(error.to_string());
    let key = PKey::hmac(secret).map_err(failed)?;
    let mut signer = Signer::new(MessageDigest::sha1(), &key).map_err(failed)?;
    let mac = signer
        .sign_oneshot_to_vec(&step.to_be_bytes())
        .map_err(failed)?;
    let at = usize::from(mac[mac.len() - 1] & 0x0f);
    let four = [mac[at] & 0x7f, mac[at + 1], mac[at + 2], mac[at + 3]];
    Ok(format!(
        "{:0DIGITS$}",
        u32::from_be_bytes(four) % 10u32.pow(DIGITS as u32)
    ))
}

/// The code an authenticator holding `secret` shows at `now`, for tests.
pub fn code_at(secret: &str, now: i64) -> Option<String> {
    totp(&unbase32(secret)?, now / STEP).ok()
}

fn base32(bytes: &[u8]) -> String {
    let mut text = String::new();
    let (mut held, mut bits) = (0u32, 0);
    for byte in bytes {
        held = (held << 8) | u32::from(*byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            text.push(char::from(BASE32[(held >> bits) as usize % 32]));
        }
    }
    if bits > 0 {
        text.push(char::from(BASE32[(held << (5 - bits)) as usize % 32]));
    }
    text
}

fn unbase32(text: &str) -> Option<Vec<u8>> {
    let mut bytes = vec![];
    let (mut held, mut bits) = (0u32, 0);
    for letter in text.bytes() {
        let value = BASE32.iter().position(|one| *one == letter)?;
        held = ((held << 5) | value as u32) & 0xffff;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            bytes.push((held >> bits) as u8);
        }
    }
    Some(bytes)
}

/// Text safe inside a URI.
fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                char::from(byte).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The SHA-1 vectors of RFC 6238, appendix B, cut to six digits.
    #[test]
    fn codes_match_the_published_ones() {
        let secret = b"12345678901234567890";
        for (seconds, code) in [
            (59, "287082"),
            (1_111_111_109, "081804"),
            (1_111_111_111, "050471"),
            (1_234_567_890, "005924"),
            (2_000_000_000, "279037"),
        ] {
            assert_eq!(totp(secret, seconds / 30).unwrap(), code, "at {seconds}");
        }
    }

    #[test]
    fn the_secret_reads_back_from_its_text() {
        assert_eq!(base32(b"foobar"), "MZXW6YTBOI");
        let secret: Vec<u8> = (0..20).map(|n| n * 13).collect();
        assert_eq!(unbase32(&base32(&secret)), Some(secret));
        assert_eq!(unbase32("not base32!"), None);
    }
}
