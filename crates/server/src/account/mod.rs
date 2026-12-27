//! Tài khoản và các khóa để gọi. Token gốc không bao giờ được lưu, chỉ SHA-256 của nó.

use rusqlite::{Connection, params};
use sha2::{Digest, Sha256};

use crate::{door::error::Trouble, random};

pub fn token_hash(token: &str) -> [u8; 32] {
    Sha256::digest(token.as_bytes()).into()
}

pub struct NewAccount<'a> {
    /// `person`, `service`, `robot`, `link` hoặc `guest`.
    pub kind: &'a str,
    pub team: Option<&'a str>,
    pub login: Option<&'a str>,
    pub name: &'a str,
}

pub fn create(db: &Connection, now: i64, account: &NewAccount) -> Result<String, Trouble> {
    let id = random::hex_id::<12>()?;
    db.execute(
        "INSERT INTO account (id, kind, team, login, name, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, account.kind, account.team, account.login, account.name, now],
    )?;
    Ok(id)
}

pub struct NewCredential<'a> {
    pub account: &'a str,
    /// `session`, `key` hoặc `reset`.
    pub kind: &'a str,
    pub name: &'a str,
    pub client: Option<&'a str>,
    /// `KeyLimits` dạng JSON.
    pub limits: &'a str,
    pub expires_at: Option<i64>,
}

/// ID và token của một khóa vừa cấp. Token chỉ tồn tại trong câu trả lời này.
pub struct Issued {
    pub id: String,
    pub token: String,
}

pub fn issue(db: &Connection, now: i64, new: &NewCredential) -> Result<Issued, Trouble> {
    let prefix = match new.kind {
        "session" => "s1s_",
        "reset" => "s1p_",
        _ => "s1k_",
    };
    let token = random::token(prefix)?;
    let id = random::hex_id::<12>()?;
    let hint: String = token.chars().skip(token.chars().count() - 4).collect();
    db.execute(
        "INSERT INTO credential (id, account, kind, name, client, team, owner, hash, hint, limits,
                                 created_at, expires_at)
         VALUES (?1, ?2, ?3, ?4, ?5, (SELECT team FROM account WHERE id = ?2), ?2, ?6, ?7, ?8, ?9, ?10)",
        params![
            id,
            new.account,
            new.kind,
            new.name,
            new.client,
            token_hash(&token),
            hint,
            new.limits,
            now,
            new.expires_at
        ],
    )?;
    Ok(Issued { id, token })
}
