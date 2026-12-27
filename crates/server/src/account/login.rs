//! Đăng nhập bằng mật khẩu, và chậm dần khi có người dò.

use std::{
    collections::HashMap,
    net::IpAddr,
    sync::{Mutex, PoisonError},
};

use axum::http::Method;
use rusqlite::{OptionalExtension, params};
use s1post_wire::{ClientKind, Login, SignedIn};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{NewCredential, issue, me, normal_login, password, revoke_all};
use crate::{
    audit,
    clock::DAY,
    door::{Call, Endpoint, error::Trouble},
};

/// Phiên không giữ đăng nhập sống chừng này.
pub const SHORT_SESSION: i64 = 12 * 60 * 60 * 1000;
const RESET_LIFE: i64 = 60 * 60 * 1000;

const ACCOUNT_TRIES: u32 = 5;
const ADDRESS_TRIES: u32 = 20;
const LONGEST_WAIT: i64 = 60_000;
/// Lâu không thử gì thì quên số lần sai.
const FORGET: i64 = 15 * 60 * 1000;
const KEPT: usize = 10_000;

#[derive(Clone, PartialEq, Eq, Hash)]
enum Who {
    Login(String),
    Address(IpAddr),
}

/// Số lần sai liền, chỉ giữ trong bộ nhớ. Không khóa hẳn tài khoản: khóa hẳn là cách để người lạ khóa
/// chủ nhà.
#[derive(Default)]
pub struct Attempts(Mutex<HashMap<Who, (u32, i64)>>);

impl Attempts {
    /// Ghi trước là sai, để nhiều lượt cùng lúc không lọt; đúng thì [`Attempts::succeeded`] gỡ ra.
    /// Phải chờ thì trả số giây.
    pub fn start(&self, login: &str, ip: IpAddr, now: i64) -> Result<(), u64> {
        let keys = [
            (Who::Login(login.into()), ACCOUNT_TRIES),
            (Who::Address(ip), ADDRESS_TRIES),
        ];
        let mut tries = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if tries.len() >= KEPT {
            tries.retain(|_, (_, last)| now - *last < FORGET);
        }
        for (key, free) in &keys {
            let Some(&(failed, last)) = tries.get(key) else {
                continue;
            };
            if now - last >= FORGET {
                tries.remove(key);
            } else if failed >= *free {
                let wait = (1000i64 << (failed - free).min(6)).min(LONGEST_WAIT);
                if now < last + wait {
                    return Err(((last + wait - now) as u64).div_ceil(1000));
                }
            }
        }
        for (key, _) in keys {
            let entry = tries.entry(key).or_default();
            *entry = (entry.0 + 1, now);
        }
        Ok(())
    }

    /// Thời gian chờ tính từ lúc biết là sai, không phải từ lúc bắt đầu thử: băm mật khẩu khi máy bận
    /// có thể lâu hơn cả khoảng chờ.
    pub fn failed(&self, login: &str, ip: IpAddr, now: i64) {
        let mut tries = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        for key in [Who::Login(login.into()), Who::Address(ip)] {
            if let Some(entry) = tries.get_mut(&key) {
                entry.1 = entry.1.max(now);
            }
        }
    }

    pub fn succeeded(&self, login: &str, ip: IpAddr) {
        let mut tries = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        tries.remove(&Who::Login(login.into()));
        if let Some(entry) = tries.get_mut(&Who::Address(ip)) {
            entry.0 = entry.0.saturating_sub(1);
        }
    }
}

struct Found {
    id: String,
    team: Option<String>,
    open: bool,
    phc: String,
    second_factor: bool,
}

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        Endpoint::open(
            Method::POST,
            "/api/v1/login",
            "chưa đăng nhập thì chưa có khóa",
            "Đăng nhập bằng mật khẩu",
            sign_in,
        ),
        Endpoint::open(
            Method::POST,
            "/api/v1/password/reset",
            "người quên mật khẩu không có khóa, chỉ có mã dùng một lần",
            "Đặt lại mật khẩu bằng mã",
            reset,
        ),
    ]
}

fn wrong() -> Trouble {
    Trouble::Api(crate::door::error::ApiError::new(
        s1post_wire::ErrorCode::Unauthorized,
        "sai tên đăng nhập hoặc mật khẩu",
    ))
}

async fn sign_in(call: Call, asked: Login) -> Result<SignedIn, Trouble> {
    let app = call.app.clone();
    let login = normal_login(&asked.login);
    if login.is_empty() || login.len() > 200 {
        return Err(wrong());
    }
    if asked.name.chars().count() > 200 {
        return Err(Trouble::invalid_field("name", "tên máy dài nhất 200 ký tự"));
    }
    app.attempts
        .start(&login, call.ip, app.clock.now())
        .map_err(Trouble::too_many)?;
    let now = app.clock.now();
    let wanted = login.clone();
    let found = app
        .store
        .readers
        .read(move |db| {
            Ok(db
                .query_row(
                    "SELECT a.id, a.team,
                            a.state = 'active' AND a.kind = 'person'
                                AND (a.expires_at IS NULL OR a.expires_at > ?2),
                            p.phc,
                            EXISTS (SELECT 1 FROM second_factor f WHERE f.account = a.id
                                    AND f.kind = 'totp' AND f.on_at IS NOT NULL)
                     FROM account a JOIN password p ON p.account = a.id WHERE a.login = ?1",
                    params![wanted, now],
                    |r| {
                        Ok(Found {
                            id: r.get(0)?,
                            team: r.get(1)?,
                            open: r.get(2)?,
                            phc: r.get(3)?,
                            second_factor: r.get(4)?,
                        })
                    },
                )
                .optional()?)
        })
        .await?;
    let phc = found.as_ref().map(|found| found.phc.clone());
    let checked = password::verify(asked.password.clone(), phc).await?;
    let found = match found {
        Some(found) if found.open && checked != password::Checked::Wrong => found,
        found => {
            app.attempts.failed(&login, call.ip, app.clock.now());
            app.denials.note(
                app.clock.now(),
                &audit::Refusal {
                    actor: found.as_ref().map(|found| found.id.clone()),
                    team: found.and_then(|found| found.team),
                    ip: Some(call.ip.to_string()),
                    act: "login".into(),
                    ..audit::Refusal::default()
                },
            );
            return Err(wrong());
        }
    };
    app.attempts.succeeded(&login, call.ip);
    // Bật và kiểm mã hai lớp thuộc phần đăng nhập sau này; đã bật thì không cho qua bằng mật khẩu.
    if found.second_factor {
        return Err(Trouble::confirm("code"));
    }
    let rehashed = match checked {
        password::Checked::Stale => Some(password::hash(asked.password).await?),
        _ => None,
    };
    let (idle, max) = (app.config.session.idle_days, app.config.session.max_days);
    let ip = call.ip.to_string();
    let server = app.server_id.clone();
    app.store
        .writer
        .run(move |tx| {
            if let Some(phc) = rehashed {
                tx.db.execute(
                    "UPDATE password SET phc = ?2 WHERE account = ?1",
                    params![found.id, phc],
                )?;
            }
            let life = match asked.stay {
                true => idle.min(max) * DAY,
                false => SHORT_SESSION,
            };
            let client = match asked.client {
                ClientKind::App => "app",
                ClientKind::Cli => "cli",
                ClientKind::Web => "web",
            };
            let session = NewCredential {
                account: &found.id,
                kind: "session",
                name: asked.name.trim(),
                client: Some(client),
                limits: "{}",
                expires_at: Some(tx.now + life),
            };
            let issued = issue(tx.db, tx.now, &session)?;
            audit::write(
                tx.db,
                tx.now,
                &audit::Entry {
                    team: found.team.as_deref(),
                    actor: Some(&found.id),
                    credential: Some(&issued.id),
                    ip: Some(&ip),
                    act: "login",
                    place: &format!("account:{}", found.id),
                    detail: json!({ "client": client, "name": asked.name }),
                    ..audit::Entry::default()
                },
            )?;
            Ok(SignedIn {
                me: me::read(tx.db, tx.now, &found.id, &issued.id)?,
                token: issued.token,
                server,
            })
        })
        .await
}

#[derive(Deserialize, JsonSchema)]
pub struct Reset {
    token: String,
    password: String,
}

#[derive(Serialize, JsonSchema)]
pub struct Done {}

/// Tạo mã đặt lại mật khẩu, dùng một lần, sống một giờ. Mã cũ của người đó hết hiệu lực.
pub fn issue_reset(db: &rusqlite::Connection, now: i64, account: &str) -> Result<String, Trouble> {
    revoke_all(db, now, account, &["reset"], None)?;
    let code = NewCredential {
        account,
        kind: "reset",
        name: "đặt lại mật khẩu",
        client: None,
        limits: "{}",
        expires_at: Some(now + RESET_LIFE),
    };
    Ok(issue(db, now, &code)?.token)
}

/// Đặt mật khẩu mới và đăng xuất mọi nơi. Khóa API còn nguyên.
pub fn set_password(
    db: &rusqlite::Connection,
    now: i64,
    account: &str,
    phc: &str,
    keep: Option<&str>,
) -> Result<Vec<String>, Trouble> {
    db.execute(
        "INSERT INTO password (account, phc, changed_at) VALUES (?1, ?2, ?3)
         ON CONFLICT (account) DO UPDATE SET phc = ?2, changed_at = ?3",
        params![account, phc, now],
    )?;
    revoke_all(db, now, account, &["session", "short", "reset"], keep)
}

async fn reset(call: Call, asked: Reset) -> Result<Done, Trouble> {
    let app = call.app.clone();
    let hash = super::token_hash(&asked.token);
    let now = app.clock.now();
    let code =
        move |db: &rusqlite::Connection| -> Result<(String, String, Option<String>), Trouble> {
            db.query_row(
                "SELECT a.id, a.login, a.team FROM credential c JOIN account a ON a.id = c.account
             WHERE c.hash = ?1 AND c.kind = 'reset' AND c.revoked_at IS NULL AND c.expires_at > ?2
               AND a.state = 'active'",
                params![hash, now],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?
            .ok_or_else(|| Trouble::invalid("mã đặt lại mật khẩu sai, đã dùng hoặc hết hạn"))
        };
    let (_, login, _) = app.store.readers.read(code).await?;
    password::check_policy("password", &asked.password, &login)?;
    let phc = password::hash(asked.password).await?;
    let ip = call.ip.to_string();
    app.store
        .writer
        .run(move |tx| {
            // Đọc lại trong giao dịch ghi: hai lượt cùng một mã thì chỉ một lượt được.
            let (account, _, team) = code(tx.db)?;
            let revoked = set_password(tx.db, tx.now, &account, &phc, None)?;
            tx.changed(|c| c.credentials.extend(revoked));
            audit::write(
                tx.db,
                tx.now,
                &audit::Entry {
                    team: team.as_deref(),
                    actor: Some(&account),
                    ip: Some(&ip),
                    act: "password.reset",
                    place: &format!("account:{account}"),
                    ..audit::Entry::default()
                },
            )?;
            Ok(Done {})
        })
        .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_wrong_tries_in_a_row_start_a_growing_wait() {
        let attempts = Attempts::default();
        let ip = IpAddr::from([10, 0, 0, 1]);
        for _ in 0..5 {
            attempts.start("linh", ip, -3000).unwrap();
        }
        attempts.failed("linh", ip, 0);
        assert_eq!(attempts.start("linh", ip, 0), Err(1));
        attempts.start("linh", ip, 1000).unwrap();
        assert_eq!(attempts.start("linh", ip, 1000), Err(2));
        attempts.start("an", ip, 1000).unwrap();
        attempts.succeeded("linh", ip);
        attempts.start("linh", ip, 1000).unwrap();
    }

    #[test]
    fn one_address_trying_many_names_is_slowed_too_and_forgiven_later() {
        let attempts = Attempts::default();
        let ip = IpAddr::from([10, 0, 0, 1]);
        for n in 0..20 {
            attempts.start(&format!("u{n}"), ip, 0).unwrap();
        }
        assert!(attempts.start("một người mới", ip, 0).is_err());
        attempts
            .start("một người mới", IpAddr::from([10, 0, 0, 2]), 0)
            .unwrap();
        attempts.start("một người mới", ip, FORGET).unwrap();
    }
}
