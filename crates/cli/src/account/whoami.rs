use anyhow::Result;
use apivo_remote::{RemoteError, Server, Token};
use apivo_wire::Me;
use serde_json::{Value, json};
use time::{OffsetDateTime, macros::format_description};

use super::{CLIENT, Known, completed, parse, remote, said, server_of, variable};
use crate::{
    args::{LogoutArgs, WhoamiArgs},
    complain,
    fail::{self, Fail},
    note, output,
};

/// Where the key in use came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    Flag,
    Environment,
    Login,
}

impl Source {
    fn name(self) -> &'static str {
        match self {
            Self::Flag => "flag",
            Self::Environment => "environment",
            Self::Login => "login",
        }
    }

    fn said(self) -> &'static str {
        match self {
            Self::Flag => "--api-key",
            Self::Environment => "APIVO_TOKEN",
            Self::Login => "apivo login",
        }
    }
}

struct Credential {
    server: Server,
    token: Token,
    source: Source,
}

/// The key to use, in this order: `--api-key`, `APIVO_TOKEN`, the saved sign-in. The app's own
/// sign-in is never borrowed.
fn resolve(known: &Known, server: Option<&str>, key: Option<&str>) -> Result<Credential> {
    let given = key
        .map(|key| (key.to_owned(), Source::Flag))
        .or_else(|| variable("TOKEN").map(|key| (key, Source::Environment)));
    let named = server.map(str::to_owned).or_else(|| variable("SERVER"));
    let server = match named {
        Some(text) => completed(known, &text)?,
        None => {
            // A key from outside may belong to any server this machine knows.
            let saved = match &given {
                Some(_) => known.servers()?,
                None => known.signed_in()?,
            };
            match saved.as_slice() {
                [only] => server_of(only)?,
                [] if given.is_none() => return Err(signed_out(None)),
                [] => {
                    return Err(Fail::usage(
                        "which server is the key for? Set APIVO_SERVER to its address or invite link",
                    )
                    .into());
                }
                _ => {
                    return Err(Fail::usage(
                        "this machine knows more than one server; name one with --server or \
                         APIVO_SERVER",
                    )
                    .into());
                }
            }
        }
    };
    if let Some((key, source)) = given {
        return Ok(Credential {
            server,
            token: Token::new(key.trim()),
            source,
        });
    }
    let session = match known.at(&server)? {
        Some(row) => known.session(&row.id)?,
        None => None,
    };
    let token = match &session {
        Some(session) => known.token(session)?,
        None => None,
    };
    let token = token.ok_or_else(|| signed_out(Some(&server)))?;
    Ok(Credential {
        server,
        token,
        source: Source::Login,
    })
}

fn signed_out(server: Option<&Server>) -> anyhow::Error {
    let place = server.map_or_else(
        || "a server".to_owned(),
        |server| server.address.to_string(),
    );
    Fail::usage(format!(
        "not signed in to {place}. Run apivo login, or set APIVO_TOKEN and APIVO_SERVER"
    ))
    .into()
}

pub fn role_of(me: &Me) -> &str {
    if me.roles.iter().any(|one| one.scope == "server") {
        return "owner";
    }
    let team = me.roles.iter().find(|one| one.scope == "team");
    team.map_or("", |one| one.role.as_str())
}

pub async fn whoami(args: WhoamiArgs) -> Result<u8> {
    let known = Known::open()?;
    let used = resolve(&known, args.server.as_deref(), args.api_key.as_deref())?;
    let link = remote(used.server.clone(), Some(used.token))?;
    let me: Me = match link.get("/api/v1/me").await {
        Ok(me) => me,
        Err(error) => {
            let message = match error {
                RemoteError::NoKey(_) => format!(
                    "the server did not accept the key from {}; it may be revoked or expired",
                    used.source.said()
                ),
                error => said(&error, &used.server),
            };
            if args.json {
                let body = fail::json(&Fail::refused(&message).into(), &message);
                output::print(format!("{body:#}\n").as_bytes())?;
            }
            complain(&message);
            return Ok(1);
        }
    };
    let text = if args.json {
        format!("{:#}\n", as_json(&me, &used.server, used.source))
    } else {
        as_text(&me, &used.server, used.source)
    };
    output::print(text.as_bytes())?;
    Ok(0)
}

fn as_json(me: &Me, server: &Server, source: Source) -> Value {
    json!({
        "server": server.address.as_str(),
        "account": { "login": me.account.login, "name": me.account.name },
        "team": me.team.as_ref().map(|team| &team.name),
        "role": role_of(me),
        "credential": {
            "kind": me.key.kind,
            "name": me.key.name,
            "source": source.name(),
            "limits": me.key.limits,
            "expiresAt": me.key.expires_at,
        },
    })
}

fn as_text(me: &Me, server: &Server, source: Source) -> String {
    let account = match &me.account.login {
        Some(login) => format!("{} ({login})", me.account.name),
        None => me.account.name.clone(),
    };
    let kind = if me.key.kind == "session" {
        "session"
    } else {
        "API key"
    };
    let mut lines = vec![("Server", server.address.to_string()), ("Account", account)];
    if let Some(team) = &me.team {
        lines.push(("Team", team.name.clone()));
    }
    if !role_of(me).is_empty() {
        lines.push(("Role", role_of(me).to_owned()));
    }
    lines.push((
        "Signed in with",
        format!("{kind} \"{}\" from {}", me.key.name, source.said()),
    ));
    let limits = serde_json::to_value(&me.key.limits).unwrap_or_default();
    if let Some(limits) = limits.as_object().filter(|limits| !limits.is_empty()) {
        let parts: Vec<String> = limits
            .iter()
            .map(|(name, value)| match value.as_str() {
                Some(value) => format!("{name} {value}"),
                None => format!("{name} {value}"),
            })
            .collect();
        lines.push(("Limited to", parts.join(", ")));
    }
    let day = me
        .key
        .expires_at
        .and_then(|at| OffsetDateTime::from_unix_timestamp(at / 1000).ok())
        .and_then(|at| at.format(format_description!("[year]-[month]-[day]")).ok());
    lines.push(("Expires", day.unwrap_or_else(|| "never".into())));
    lines
        .iter()
        .map(|(label, value)| format!("{label:<15} {}\n", crate::text::clean(value)))
        .collect()
}

pub async fn logout(args: LogoutArgs) -> Result<u8> {
    let known = Known::open()?;
    let named = args.server.or_else(|| variable("SERVER"));
    let row = match &named {
        Some(text) => known.at(&parse(text)?)?,
        None => match known.signed_in()?.as_slice() {
            [] => None,
            [only] => Some(only.clone()),
            _ => {
                return Err(Fail::usage(
                    "signed in to more than one server; name the one to sign out of",
                )
                .into());
            }
        },
    };
    let found = match &row {
        Some(row) => known.session(&row.id)?.map(|session| (row, session)),
        None => None,
    };
    let Some((row, session)) = found else {
        note("Not signed in.");
        return Ok(0);
    };
    let server = server_of(row)?;
    // Only a session ends on the server. An API key keeps working until it is revoked there.
    let is_session = known
        .token(&session)?
        .filter(|token| token.reveal().starts_with("s1s_"));
    let mut unreached = None;
    if let Some(token) = is_session.clone() {
        match remote(server.clone(), Some(token))?.logout().await {
            Ok(()) | Err(RemoteError::NoKey(_)) => {}
            Err(error) => unreached = Some(said(&error, &server)),
        }
    }
    known.db.remove_session(&row.id, &session.account, CLIENT)?;
    let used_by_app = known
        .db
        .sessions("app")?
        .iter()
        .any(|one| one.remote == row.id)
        || known
            .db
            .sync_links()?
            .iter()
            .any(|link| link.remote == row.id);
    if !used_by_app {
        known.db.remove_remote(&row.id)?;
    }
    if let Some(reason) = unreached {
        complain(&format!(
            "signed out on this machine only: {reason}. The session still counts on the server \
             until it expires; end it from another device"
        ));
        return Ok(1);
    }
    let kept = if is_session.is_some() {
        ""
    } else {
        ". The API key still works on the server; revoke it there if it is no longer needed"
    };
    output::print(format!("Signed out of {}{kept}\n", server.address).as_bytes())?;
    Ok(0)
}
