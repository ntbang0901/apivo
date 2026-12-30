//! Signing in with a password and resetting it.

use std::net::IpAddr;

use apivo_wire::{ClientKind, Login, SignedIn};
use axum::http::Method;
use rusqlite::{OptionalExtension, params};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{
    Issued, LONGEST_NAME, NewCredential, attempts::Guess, issue, me, normal_login, password,
    revoke_all, second_factor,
};
use crate::{
    app::App,
    audit,
    clock::{DAY, HOUR},
    config::Session,
    data::Tx,
    door::{Call, Endpoint, error::Trouble},
};

/// A session that is not kept signed in lives this long.
pub const SHORT_SESSION: i64 = 12 * HOUR;
/// How long the one-time code of someone who forgot their password works.
pub const RESET_LIFE: i64 = HOUR;

#[derive(Clone, Debug)]
pub(crate) struct Found {
    pub id: String,
    pub team: Option<String>,
    open: bool,
    pub phc: String,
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
    if asked.name.chars().count() > 200 {
        return Err(Trouble::invalid_field(
            "name",
            "a device name can be at most 200 characters",
        ));
    }
    let (found, checked) = check_password(&app, call.ip, &login, asked.password.clone()).await?;
    let rehashed = match checked {
        password::Checked::Stale => Some(password::hash(asked.password).await?),
        _ => None,
    };
    let session = session_of(&app);
    let ip = call.ip.to_string();
    let server = app.server_id.clone();
    let key = app.key.clone();
    let (counting, name, from) = (app.clone(), login.clone(), call.ip);
    let done = app
        .store
        .writer
        .run(move |tx| {
            still_so(tx.db, &found)?;
            // Asked of the database again: it may have been turned on since the first look.
            if second_factor::is_on(tx.db, &found.id)? {
                let Some(code) = &asked.code else {
                    return Err(Trouble::confirm("code"));
                };
                let guess = Guess::Code(&name);
                counting
                    .attempts
                    .start(guess, from, tx.now)
                    .map_err(Trouble::too_many)?;
                if !second_factor::accept(tx.db, &key, &found.id, code, tx.now)? {
                    counting.attempts.failed(guess, from, tx.now);
                    return Err(Trouble::wrong_code());
                }
                counting.attempts.succeeded(guess, from);
            }
            if let Some(phc) = rehashed {
                tx.db.execute(
                    "UPDATE password SET phc = ?2 WHERE account = ?1",
                    params![found.id, phc],
                )?;
            }
            let new = Arriving {
                account: &found.id,
                team: found.team.as_deref(),
                client: match asked.client {
                    ClientKind::App => "app",
                    ClientKind::Cli => "cli",
                    ClientKind::Web => "web",
                },
                name: asked.name.trim(),
                stay: asked.stay,
                ip: &ip,
                detail: json!({}),
            };
            let issued = open_session(tx, session, &new)?;
            Ok(SignedIn {
                me: me::read(tx.db, tx.now, &found.id, &issued.id)?,
                token: issued.token,
                server,
            })
        })
        .await;
    match &done {
        Ok(_) => app.attempts.succeeded(Guess::Password(&login), call.ip),
        Err(_) => app
            .attempts
            .failed(Guess::Password(&login), call.ip, app.clock.now()),
    }
    done
}

/// The person behind a username and password. The try is counted before looking and stays counted:
/// the caller clears it once every check has passed.
pub(crate) async fn check_password(
    app: &App,
    ip: IpAddr,
    login: &str,
    given: String,
) -> Result<(Found, password::Checked), Trouble> {
    if login.is_empty() || login.chars().count() > LONGEST_NAME {
        return Err(wrong());
    }
    app.attempts
        .start(Guess::Password(login), ip, app.clock.now())
        .map_err(Trouble::too_many)?;
    let now = app.clock.now();
    let wanted = login.to_owned();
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
    let checked = password::verify(given, phc).await?;
    match found {
        Some(found) if found.open && checked != password::Checked::Wrong => Ok((found, checked)),
        found => {
            app.attempts
                .failed(Guess::Password(login), ip, app.clock.now());
            app.denials.note(
                app.clock.now(),
                &audit::Refusal {
                    actor: found.as_ref().map(|found| found.id.clone()),
                    team: found.and_then(|found| found.team),
                    ip: Some(ip.to_string()),
                    act: "login".into(),
                    ..audit::Refusal::default()
                },
            );
            Err(wrong())
        }
    }
}

/// Checking a password takes long enough for someone to turn the account off or give it another
/// password meanwhile, and a session made after that would outlive it.
pub(crate) fn still_so(db: &rusqlite::Connection, found: &Found) -> Result<(), Trouble> {
    let is_still_so: bool = db.query_row(
        "SELECT EXISTS (SELECT 1 FROM account a JOIN password p ON p.account = a.id
                        WHERE a.id = ?1 AND a.state = 'active' AND p.phc = ?2)",
        params![found.id, found.phc],
        |r| r.get(0),
    )?;
    if !is_still_so {
        return Err(wrong());
    }
    Ok(())
}

/// How long sessions live on this server.
pub(crate) fn session_of(app: &App) -> Session {
    app.in_force().session
}

/// A sign-in that has passed every check.
pub(crate) struct Arriving<'a> {
    pub account: &'a str,
    pub team: Option<&'a str>,
    pub client: &'a str,
    pub name: &'a str,
    pub stay: bool,
    pub ip: &'a str,
    /// Added to the audit line.
    pub detail: serde_json::Value,
}

pub(crate) fn open_session(tx: &Tx, session: Session, new: &Arriving) -> Result<Issued, Trouble> {
    let life = match new.stay {
        true => session.idle_days.min(session.max_days) * DAY,
        false => SHORT_SESSION,
    };
    let credential = NewCredential {
        account: new.account,
        kind: "session",
        name: new.name,
        client: Some(new.client),
        limits: "{}",
        expires_at: Some(tx.now + life),
    };
    let issued = issue(tx.db, tx.now, &credential)?;
    let mut detail = json!({ "client": new.client, "name": new.name });
    if let (Some(into), Some(more)) = (detail.as_object_mut(), new.detail.as_object()) {
        into.extend(more.clone());
    }
    audit::write(
        tx.db,
        tx.now,
        &audit::Entry {
            team: new.team,
            actor: Some(new.account),
            credential: Some(&issued.id),
            ip: Some(new.ip),
            act: "login",
            place: &format!("account:{}", new.account),
            detail,
            ..audit::Entry::default()
        },
    )?;
    Ok(issued)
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
    let login = asked.login.as_deref();
    use_code(&call.app, call.ip, &asked.token, asked.password, login).await?;
    Ok(Done {})
}

/// Whose code this is, when it still works.
pub(crate) fn code_holder(
    db: &rusqlite::Connection,
    now: i64,
    token: &str,
) -> Result<(String, String, Option<String>), Trouble> {
    db.query_row(
        "SELECT a.id, a.login, a.team FROM credential c JOIN account a ON a.id = c.account
         WHERE c.hash = ?1 AND c.kind = 'reset' AND c.revoked_at IS NULL AND c.expires_at > ?2
           AND a.state = 'active'",
        params![super::token_hash(token), now],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .optional()?
    .ok_or_else(|| {
        Trouble::invalid(
            "the one-time code is wrong, already used or expired; ask the server owner for a new one",
        )
    })
}

/// Sets the password of whoever the code belongs to, and spends the code.
pub(crate) async fn use_code(
    app: &App,
    ip: IpAddr,
    token: &str,
    password: String,
    typed_login: Option<&str>,
) -> Result<(), Trouble> {
    let token = token.to_owned();
    let now = app.clock.now();
    let code = token.clone();
    let (_, login, _) = app
        .store
        .readers
        .read(move |db| code_holder(db, now, &code))
        .await?;
    if typed_login.is_some_and(|typed| normal_login(typed) != login) {
        return Err(Trouble::invalid(
            "this one-time code belongs to another username",
        ));
    }
    password::check_policy("password", &password, &login)?;
    let phc = password::hash(password).await?;
    let ip = ip.to_string();
    app.store
        .writer
        .run(move |tx| {
            // Read again inside the write transaction: of two calls with the same code only one
            // succeeds.
            let (account, _, team) = code_holder(tx.db, now, &token)?;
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
            Ok(())
        })
        .await
}
