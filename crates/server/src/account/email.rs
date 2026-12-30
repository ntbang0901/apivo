//! The mail address on an account, and the link sent there when its password is forgotten.

use std::sync::Arc;

use apivo_access::Caller;
use axum::http::Method;
use rusqlite::params;
use schemars::JsonSchema;
use serde::Deserialize;

use super::{NewCredential, issue, login::Done};
use crate::{
    app::App,
    audit,
    clock::HOUR,
    door::{Call, Endpoint, error::Trouble},
};

const LONGEST: usize = 254;
/// What tells a mailed code from one the owner handed over.
const MAILED: &str = "emailed reset";

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        Endpoint::session(
            Method::PATCH,
            "/api/v1/me/email",
            "Set the mail address for resetting a forgotten password",
            change,
        ),
        Endpoint::open(
            Method::POST,
            "/api/v1/password/forgot",
            "someone who forgot their password has no key",
            "Mail a link to choose a new password",
            forgot,
        ),
    ]
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Address {
    /// Empty to remove it.
    email: String,
}

/// Nothing for an address that cannot be one.
fn tidied(typed: &str) -> Option<String> {
    let address = typed.trim().to_lowercase();
    let sound = address.len() <= LONGEST && address.parse::<lettre::Address>().is_ok();
    sound.then_some(address)
}

/// Only the person themselves: whoever can set an address can take the account through it.
async fn change(call: Call, _: Caller, asked: Address) -> Result<Done, Trouble> {
    call.session_only()?;
    call.confirmed()?;
    let email = match asked.email.trim() {
        "" => None,
        typed => Some(
            tidied(typed)
                .ok_or_else(|| Trouble::invalid_field("email", "this is not a mail address"))?,
        ),
    };
    let ip = call.ip.to_string();
    call.write(move |tx, _, who| {
        tx.db.execute(
            "UPDATE account SET email = ?2 WHERE id = ?1",
            params![who.account, email],
        )?;
        // A link already sent to the old address must stop working.
        forget_mailed(tx.db, tx.now, &who.account)?;
        let team: Option<String> = tx.db.query_row(
            "SELECT team FROM account WHERE id = ?1",
            [&who.account],
            |r| r.get(0),
        )?;
        audit::write(
            tx.db,
            tx.now,
            &audit::Entry {
                team: team.as_deref(),
                actor: Some(&who.account),
                credential: Some(&who.credential),
                ip: Some(&ip),
                act: "email.change",
                place: &format!("account:{}", who.account),
                ..audit::Entry::default()
            },
        )?;
        Ok(Done {})
    })
    .await
}

fn forget_mailed(db: &rusqlite::Connection, now: i64, account: &str) -> Result<(), Trouble> {
    db.execute(
        "UPDATE credential SET revoked_at = ?2
         WHERE account = ?1 AND kind = 'reset' AND name = ?3 AND revoked_at IS NULL",
        params![account, now, MAILED],
    )?;
    Ok(())
}

/// Answers before looking anything up, so neither the words nor the time tell whether the address
/// belongs to someone.
async fn forgot(call: Call, asked: Address) -> Result<Done, Trouble> {
    if call.app.mail.is_none() {
        return Err(Trouble::invalid(
            "this server sends no mail; ask the server owner for a one-time code",
        ));
    }
    let Some(address) = tidied(&asked.email) else {
        return Err(Trouble::invalid_field(
            "email",
            "this is not a mail address",
        ));
    };
    let app = call.app.clone();
    tokio::spawn(async move {
        if let Err(trouble) = send_links(&app, &address).await {
            app.log.error(
                app.clock.now(),
                None,
                &format!("could not send mail: {trouble}"),
            );
        }
    });
    Ok(Done {})
}

async fn send_links(app: &Arc<App>, address: &str) -> Result<(), String> {
    let Some(mail) = &app.mail else {
        return Ok(());
    };
    let wanted = address.to_owned();
    let found: Vec<(String, String)> = app
        .store
        .readers
        .read(move |db| {
            let mut query = db.prepare(
                "SELECT id, login FROM account
                 WHERE email = ?1 AND kind = 'person' AND state = 'active' AND login IS NOT NULL",
            )?;
            let rows = query.query_map([&wanted], |r| Ok((r.get(0)?, r.get(1)?)))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
        .await
        .map_err(|trouble| trouble.to_string())?;
    // Counted only for an address somebody has, so strangers cannot fill the memory of it.
    if found.is_empty() || !mail.may_send(address, app.clock.now()) {
        return Ok(());
    }
    let server = app.address.get().cloned().unwrap_or_default();
    for (account, login) in found {
        let code = app
            .store
            .writer
            .run(move |tx| {
                forget_mailed(tx.db, tx.now, &account)?;
                let code = NewCredential {
                    account: &account,
                    kind: "reset",
                    name: MAILED,
                    client: None,
                    limits: "{}",
                    expires_at: Some(tx.now + HOUR),
                };
                Ok(issue(tx.db, tx.now, &code)?.token)
            })
            .await
            .map_err(|trouble| trouble.to_string())?;
        mail.send(
            address,
            "Choose a new password",
            letter(&login, &server, &code),
        )
        .await?;
    }
    Ok(())
}

fn letter(login: &str, server: &str, code: &str) -> String {
    format!(
        "Someone, probably you, asked to choose a new password for {login} on {server}.\n\n\
         Open this link. It works once, for one hour:\n\n{server}/reset?code={code}\n\n\
         If your browser warns about the server's certificate, don't go past the warning. In \
         the app, choose \"I have a reset link\" on the sign-in step and paste the link there.\n\n\
         If you didn't ask for this, ignore this mail. Your password stays the same.\n"
    )
}
