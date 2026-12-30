//! Signing in through the browser: the app opens `/sign-in`, the person types their password into
//! the server's own page, and the browser goes back to the app with a code that is worth a session
//! only together with a secret the app never showed anyone.

mod page;
pub(crate) mod pending;
mod reset;

use std::{collections::HashMap, net::IpAddr};

use apivo_wire::{SignedIn, TokenRequest};
use axum::{
    body::to_bytes,
    extract::Request,
    http::{Method, StatusCode, header},
    response::Response,
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::{
    account::{self, attempts::Guess, login, normal_login, second_factor},
    audit,
    door::{Call, Endpoint, error::Trouble, foreign_origin},
};
use pending::{Asked, Redeemed, Step};

/// A form holds a name, a password and what the app sent.
const LARGEST_FORM: usize = 16 * 1024;
const LONGEST_MACHINE: usize = 100;

pub fn endpoints() -> Vec<Endpoint> {
    let mut all = vec![
        Endpoint::raw_open(
            Method::GET,
            "/sign-in",
            "the person has no key before signing in",
            "The sign-in page the app opens",
            look,
        ),
        Endpoint::raw_open(
            Method::POST,
            "/sign-in",
            "the person has no key before signing in",
            "Sign in from that page",
            enter,
        ),
        Endpoint::open(
            Method::POST,
            "/api/v1/token",
            "the one-time code and the app's secret are what prove who calls",
            "Trade a browser sign-in code for a session",
            token,
        ),
    ];
    all.extend(reset::endpoints());
    all
}

fn fields(text: &[u8]) -> HashMap<String, String> {
    url::form_urlencoded::parse(text).into_owned().collect()
}

/// Only the app's own listener on this very machine may get the code.
fn is_own_machine(back: &str) -> bool {
    back.strip_prefix("http://127.0.0.1:")
        .and_then(|rest| rest.strip_suffix('/'))
        .is_some_and(|port| {
            port.bytes().all(|byte| byte.is_ascii_digit())
                && port.parse::<u16>().is_ok_and(|port| port > 0)
        })
}

fn is_plain(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 200
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

fn asked(given: &HashMap<String, String>) -> Option<Asked> {
    let text = |name: &str| given.get(name).map_or("", String::as_str);
    let back = text("return");
    let challenge = text("challenge");
    let state = text("state");
    let client = match text("client") {
        "app" => "app",
        "cli" => "cli",
        _ => return None,
    };
    let name: String = text("name")
        .trim()
        .chars()
        .filter(|one| !one.is_control())
        .take(LONGEST_MACHINE)
        .collect();
    let is_sound = is_own_machine(back) && challenge.len() == 43 && is_plain(challenge);
    (is_sound && is_plain(state)).then(|| Asked {
        back: back.into(),
        challenge: challenge.into(),
        state: state.into(),
        client,
        name: if name.is_empty() {
            "an unnamed machine".into()
        } else {
            name
        },
        stay: true,
    })
}

const BROKEN_LINK: &str =
    "This sign-in link is not complete. Go back to the app and start signing in again.";

/// The host people type, for the page to say which server this is.
fn server_name(call: &Call) -> String {
    let origin = call.app.origin.get().map_or("", String::as_str);
    origin
        .split_once("://")
        .map_or(origin, |(_, host)| host)
        .into()
}

async fn look(call: Call, request: Request) -> Result<Response, Trouble> {
    let given = fields(request.uri().query().unwrap_or_default().as_bytes());
    Ok(match asked(&given) {
        Some(asked) => page::password(StatusCode::OK, &server_name(&call), &asked, "", None),
        None => page::problem(StatusCode::BAD_REQUEST, BROKEN_LINK),
    })
}

async fn enter(call: Call, request: Request) -> Result<Response, Trouble> {
    // Another site must not be able to sign the person in as somebody else.
    if foreign_origin(&call.app, request.headers()) {
        let own = call.app.origin.get().map_or("", String::as_str);
        let message = format!(
            "This page was opened under another address than the server's own, {own}. Sign in with \
             that address, or set \"address\" in server.yaml to the one you use."
        );
        return Ok(page::problem(StatusCode::FORBIDDEN, &message));
    }
    let is_form = request
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("application/x-www-form-urlencoded"));
    let body = to_bytes(request.into_body(), LARGEST_FORM).await;
    let (true, Ok(body)) = (is_form, body) else {
        return Ok(page::problem(StatusCode::BAD_REQUEST, BROKEN_LINK));
    };
    let given = fields(&body);
    let Some(mut asked) = asked(&given) else {
        return Ok(page::problem(StatusCode::BAD_REQUEST, BROKEN_LINK));
    };
    asked.stay = given.contains_key("stay");
    match given.get("ticket") {
        Some(ticket) => {
            let typed = given.get("code").map_or("", |code| code.trim());
            second_step(&call, asked, ticket, typed).await
        }
        None => first_step(&call, asked, &given).await,
    }
}

/// The page to show again after a refusal, with the status a program would expect.
fn said(trouble: &Trouble) -> (StatusCode, String) {
    match trouble {
        Trouble::Api(error) if error.code == apivo_wire::ErrorCode::TooMany => (
            StatusCode::TOO_MANY_REQUESTS,
            format!(
                "Too many tries. Wait {} seconds, then try again.",
                error.retry_after.unwrap_or(60)
            ),
        ),
        _ => (StatusCode::OK, "Wrong username or password.".into()),
    }
}

async fn first_step(
    call: &Call,
    asked: Asked,
    given: &HashMap<String, String>,
) -> Result<Response, Trouble> {
    let app = call.app.clone();
    let typed = given.get("login").map_or("", String::as_str);
    let login = normal_login(typed);
    let password = given.get("password").cloned().unwrap_or_default();
    let found = match login::check_password(&app, call.ip, &login, password).await {
        Ok((found, _)) => found,
        Err(trouble @ Trouble::Api(_)) => {
            let (status, message) = said(&trouble);
            let server = server_name(call);
            return Ok(page::password(
                status,
                &server,
                &asked,
                typed,
                Some(&message),
            ));
        }
        Err(trouble) => return Err(trouble),
    };
    let account = found.id.clone();
    let needs_code = app
        .store
        .readers
        .read(move |db| Ok(second_factor::is_on(db, &account)?))
        .await?;
    let now = app.clock.now();
    app.attempts.succeeded(Guess::Password(&login), call.ip);
    if needs_code {
        let step = Step {
            person: found,
            login,
            asked: asked.clone(),
        };
        let ticket = app.sign_ins.wait_for_code(step, now)?;
        let server = server_name(call);
        return Ok(page::code(StatusCode::OK, &server, &asked, &ticket, None));
    }
    let code = app.sign_ins.issue(None, found, asked.clone(), now)?;
    Ok(sent_back(&asked, &code))
}

async fn second_step(
    call: &Call,
    asked: Asked,
    ticket: &str,
    typed: &str,
) -> Result<Response, Trouble> {
    let app = call.app.clone();
    let server = server_name(call);
    let Some(step) = app.sign_ins.step(ticket, app.clock.now()) else {
        let message = "That took too long. Sign in again.";
        return Ok(page::password(
            StatusCode::OK,
            &server,
            &asked,
            "",
            Some(message),
        ));
    };
    // Guessing codes is slowed like guessing passwords.
    let login = step.login.clone();
    let guess = Guess::Code(&login);
    if let Err(seconds) = app.attempts.start(guess, call.ip, app.clock.now()) {
        let (status, message) = said(&Trouble::too_many(seconds));
        return Ok(page::code(
            status,
            &server,
            &step.asked,
            ticket,
            Some(&message),
        ));
    }
    let (key, account, typed) = (app.key.clone(), step.person.id.clone(), typed.to_owned());
    let is_right = app
        .store
        .writer
        .run(move |tx| second_factor::accept(tx.db, &key, &account, &typed, tx.now))
        .await?;
    // What the person just ticked wins over what the first page had.
    let mut kept = step.asked.clone();
    kept.stay = asked.stay;
    if !is_right {
        app.attempts.failed(guess, call.ip, app.clock.now());
        let message = "That code is wrong or already used.";
        return Ok(page::code(
            StatusCode::OK,
            &server,
            &kept,
            ticket,
            Some(message),
        ));
    }
    app.attempts.succeeded(guess, call.ip);
    let code = app
        .sign_ins
        .issue(Some(ticket), step.person, kept.clone(), app.clock.now())?;
    Ok(sent_back(&kept, &code))
}

fn sent_back(asked: &Asked, code: &str) -> Response {
    // Both are letters, digits, `-` and `_`, checked on the way in or made here.
    page::back_to(&format!("{}?code={code}&state={}", asked.back, asked.state))
}

fn refused() -> Trouble {
    Trouble::invalid("this sign-in code is wrong, used or too old; start signing in again")
}

async fn token(call: Call, given: TokenRequest) -> Result<SignedIn, Trouble> {
    let app = call.app.clone();
    let (person, asked) = match app.sign_ins.redeem(&given.code, app.clock.now()) {
        Redeemed::First(person, asked) => (person, asked),
        Redeemed::Again(session) => {
            // Somebody else has seen the code, so whoever got there first may be the wrong one.
            if let Some(session) = session {
                end(&call, session).await?;
            }
            return Err(refused());
        }
        Redeemed::Unknown => return Err(refused()),
    };
    let proof = URL_SAFE_NO_PAD.encode(Sha256::digest(given.verifier.as_bytes()));
    if proof != asked.challenge {
        return Err(refused());
    }
    let server = app.server_id.clone();
    let session = login::session_of(&app);
    let ip = call.ip;
    let (made, signed) = app
        .store
        .writer
        .run(move |tx| {
            login::still_so(tx.db, &person)?;
            let ip = ip.to_string();
            let new = login::Arriving {
                account: &person.id,
                team: person.team.as_deref(),
                client: asked.client,
                name: &asked.name,
                stay: asked.stay,
                ip: &ip,
                detail: json!({ "via": "browser" }),
            };
            let issued = login::open_session(tx, session, &new)?;
            let signed = SignedIn {
                me: account::me::read(tx.db, tx.now, &person.id, &issued.id)?,
                token: issued.token,
                server,
            };
            Ok((issued.id, signed))
        })
        .await?;
    if app.sign_ins.made(&given.code, &made) {
        end(&call, made).await?;
        return Err(refused());
    }
    Ok(signed)
}

/// Ends the session a code made, once the code shows up a second time.
async fn end(call: &Call, session: String) -> Result<(), Trouble> {
    let ip: IpAddr = call.ip;
    call.app
        .store
        .writer
        .run(move |tx| {
            let owner: Option<(String, Option<String>)> = tx
                .db
                .query_row(
                    "SELECT a.id, a.team FROM credential c JOIN account a ON a.id = c.account
                     WHERE c.id = ?1 AND c.revoked_at IS NULL",
                    [&session],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .ok();
            let Some((account, team)) = owner else {
                return Ok(());
            };
            tx.db.execute(
                "UPDATE credential SET revoked_at = ?2 WHERE id = ?1",
                rusqlite::params![session, tx.now],
            )?;
            tx.changed(|changed| changed.credentials.extend([session.clone()]));
            audit::write(
                tx.db,
                tx.now,
                &audit::Entry {
                    team: team.as_deref(),
                    actor: Some(&account),
                    credential: Some(&session),
                    ip: Some(&ip.to_string()),
                    act: "login.reused",
                    place: &format!("account:{account}"),
                    ..audit::Entry::default()
                },
            )?;
            Ok(())
        })
        .await
}
