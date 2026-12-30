//! Signing in with a password and resetting it.

use apivo_wire::{ClientKind, Login, SignedIn};
use axum::http::Method;
use rusqlite::{OptionalExtension, params};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{
    LONGEST_NAME, NewCredential, issue, me, normal_login, password, revoke_all, second_factor,
};
use crate::{
    audit,
    clock::DAY,
    door::{Call, Endpoint, error::Trouble},
};

/// A session that is not kept signed in lives this long.
pub const SHORT_SESSION: i64 = 12 * 60 * 60 * 1000;
const RESET_LIFE: i64 = 60 * 60 * 1000;

struct Found {
    id: String,
    team: Option<String>,
    open: bool,
    phc: String,
}

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        Endpoint::open(
            Method::POST,
            "/api/v1/login",
            "there is no key before signing in",
            "Sign in with a password",
            sign_in,
        ),
        Endpoint::open(
            Method::POST,
            "/api/v1/password/reset",
            "someone who forgot their password has no key, only a one-time code",
            "Reset a password with a code",
            reset,
        ),
    ]
}

fn wrong() -> Trouble {
    Trouble::Api(crate::door::error::ApiError::new(
        apivo_wire::ErrorCode::Unauthorized,
        "wrong login name or password",
    ))
}

async fn sign_in(call: Call, asked: Login) -> Result<SignedIn, Trouble> {
    let app = call.app.clone();
    let login = normal_login(&asked.login);
    if login.is_empty() || login.chars().count() > LONGEST_NAME {
        return Err(wrong());
    }
    if asked.name.chars().count() > 200 {
        return Err(Trouble::invalid_field(
            "name",
            "a device name can be at most 200 characters",
        ));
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
                            p.phc
                     FROM account a JOIN password p ON p.account = a.id WHERE a.login = ?1",
                    params![wanted, now],
                    |r| {
                        Ok(Found {
                            id: r.get(0)?,
                            team: r.get(1)?,
                            open: r.get(2)?,
                            phc: r.get(3)?,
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
    // The try stays counted until the code, when there is one to give, has been checked too: whoever
    // knows the password must not get to guess codes freely.
    let rehashed = match checked {
        password::Checked::Stale => Some(password::hash(asked.password).await?),
        _ => None,
    };
    let (idle, max) = (app.config.session.idle_days, app.config.session.max_days);
    let ip = call.ip.to_string();
    let server = app.server_id.clone();
    let key = app.key.clone();
    let done = app
        .store
        .writer
        .run(move |tx| {
            // Checking the password takes long enough for someone to turn the account off or give it
            // another password meanwhile, and a session made after that would outlive it.
            let is_still_so: bool = tx.db.query_row(
                "SELECT EXISTS (SELECT 1 FROM account a JOIN password p ON p.account = a.id
                                WHERE a.id = ?1 AND a.state = 'active' AND p.phc = ?2)",
                params![found.id, found.phc],
                |r| r.get(0),
            )?;
            if !is_still_so {
                return Err(wrong());
            }
            // Asked of the database again: it may have been turned on since the first look.
            if second_factor::is_on(tx.db, &found.id)? {
                let Some(code) = &asked.code else {
                    return Err(Trouble::confirm("code"));
                };
                if !second_factor::accept(tx.db, &key, &found.id, code, tx.now)? {
                    return Err(Trouble::wrong_code());
                }
            }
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
        .await;
    match &done {
        Ok(_) => app.attempts.succeeded(&login, call.ip),
        Err(_) => app.attempts.failed(&login, call.ip, app.clock.now()),
    }
    done
}

#[derive(Deserialize, JsonSchema)]
pub struct Reset {
    token: String,
    password: String,
    /// The name the person is about to sign in with. When it is not the code's, nothing changes:
    /// the code would otherwise be spent on an account they cannot name.
    #[serde(default)]
    login: Option<String>,
}

#[derive(Serialize, JsonSchema)]
pub struct Done {}

/// Creates a password reset code, used once, valid for one hour. The person's earlier code stops
/// working.
pub fn issue_reset(db: &rusqlite::Connection, now: i64, account: &str) -> Result<String, Trouble> {
    issue_code(db, now, account, RESET_LIFE)
}

/// Like [`issue_reset`], valid for `life` milliseconds.
pub fn issue_code(
    db: &rusqlite::Connection,
    now: i64,
    account: &str,
    life: i64,
) -> Result<String, Trouble> {
    revoke_all(db, now, account, &["reset"], None)?;
    let code = NewCredential {
        account,
        kind: "reset",
        name: "password reset",
        client: None,
        limits: "{}",
        expires_at: Some(now + life),
    };
    Ok(issue(db, now, &code)?.token)
}

/// Sets a new password and signs out everywhere. API keys stay as they are.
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
            .ok_or_else(|| {
                Trouble::invalid(
                    "the one-time code is wrong, already used or expired; ask the server owner for \
                        a new one",
                )
            })
        };
    let (_, login, _) = app.store.readers.read(code).await?;
    if asked
        .login
        .is_some_and(|typed| normal_login(&typed) != login)
    {
        return Err(Trouble::invalid(
            "this one-time code belongs to another username",
        ));
    }
    password::check_policy("password", &asked.password, &login)?;
    let phc = password::hash(asked.password).await?;
    let ip = call.ip.to_string();
    app.store
        .writer
        .run(move |tx| {
            // Read again inside the write transaction: of two calls with the same code only one
            // succeeds.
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
