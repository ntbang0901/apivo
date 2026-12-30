use std::io::{self, IsTerminal, Read};

use anyhow::{Context, Result};
use apivo_core::APP_NAME;
use apivo_local::{RemoteRow, SessionRow};
use apivo_remote::{Remote, RemoteError, Server, Token};
use apivo_wire::{ClientKind, ErrorCode, Login, Me, SignedIn};

use super::{
    CLIENT, Known, browser, completed, is_session, remote, said, server_of, variable,
    whoami::role_of,
};
use crate::{
    args::LoginArgs,
    ask::{Answer, hidden, line},
    complain,
    fail::Fail,
    note, output,
};

/// The server took nothing: a wrong password or a key it does not accept.
const REFUSED: u8 = 1;

/// What the sign-in ended with: who it is, and the token to keep.
struct Entered {
    me: Me,
    token: Token,
    /// Typed at the prompt; empty for an API key.
    login: String,
}

pub async fn login(args: LoginArgs) -> Result<u8> {
    let known = Known::open()?;
    let server = chosen(&known, args.server.as_deref()).await?;
    let link = remote(server.clone(), None)?;
    let hello = match link.hello().await {
        Ok(hello) => hello,
        Err(error) => return Ok(refused(&said(&error, &server))),
    };
    check_place(&known, &hello.server, &server)?;
    let entered = match args.with_api_key {
        Some(given) => with_key(&server, given).await?,
        None if !args.no_browser && browser::is_usable(&server, &hello) => {
            with_browser(&link, &server, args.name.as_deref()).await?
        }
        None => with_password(&link, args.name.as_deref()).await?,
    };
    let Some(entered) = entered else {
        return Ok(REFUSED);
    };
    let earlier = known.session(&hello.server)?;
    let replaced = match &earlier {
        Some(session) => known.token(session)?,
        None => None,
    };
    let was_here = known.at(&server)?.is_some_and(|row| row.id == hello.server);
    keep(&known, &hello.server, &server, &entered)?;
    // Left alone it would stay in the list of devices with nobody able to use it. Never sent to
    // another address than the one it was made at.
    if let Some(token) = replaced.filter(|token| was_here && is_session(token)) {
        let _ = remote(server.clone(), Some(token))?.logout().await;
    }
    let me = &entered.me;
    let role = role_of(me);
    let who = match &me.account.login {
        Some(login) if *login != me.account.name => format!("{} ({login})", me.account.name),
        _ => me.account.name.clone(),
    };
    let with = match me.key.kind.as_str() {
        "session" => String::new(),
        _ => format!(" with the API key \"{}\"", me.key.name),
    };
    let role = if role.is_empty() {
        String::new()
    } else {
        format!(", {role}")
    };
    output::print(format!("Signed in to {}{with} as {who}{role}\n", server.address).as_bytes())?;
    Ok(0)
}

fn refused(message: &str) -> u8 {
    complain(message);
    REFUSED
}

/// The server named on the command line or in the environment, else the only one known, else asked
/// for.
async fn chosen(known: &Known, given: Option<&str>) -> Result<Server> {
    if let Some(text) = given.map(str::to_owned).or_else(|| variable("SERVER")) {
        return completed(known, &text);
    }
    if let [only] = known.servers()?.as_slice() {
        return server_of(only);
    }
    match line("Server address or invite link: ").await {
        Answer::Typed(text) if !text.trim().is_empty() => completed(known, &text),
        Answer::Nobody => Err(Fail::usage(
            "no server given: add its address or invite link, or set APIVO_SERVER",
        )
        .into()),
        _ => Err(Fail::usage("no server given").into()),
    }
}

/// The app's sign-in follows the saved address, so this program must not move it somewhere else.
fn check_place(known: &Known, id: &str, server: &Server) -> Result<()> {
    let Some(row) = known.servers()?.into_iter().find(|row| row.id == id) else {
        return Ok(());
    };
    let saved = server_of(&row)?;
    let same = saved.address == server.address && saved.pin == server.pin;
    let used_by_app = known.db.sessions("app")?.iter().any(|one| one.remote == id)
        || known.db.sync_links()?.iter().any(|link| link.remote == id);
    if !same && used_by_app {
        return Err(Fail::refused(format!(
            "this machine already knows this server at {}. Sign in with that address, or remove \
             the server in {APP_NAME} first (Settings, Sync servers)",
            row.address
        ))
        .into());
    }
    Ok(())
}

async fn with_browser(
    link: &Remote,
    server: &Server,
    name: Option<&str>,
) -> Result<Option<Entered>> {
    let signed = browser::sign_in(link, server, name).await?;
    Ok(signed.map(|signed| Entered {
        login: signed.me.account.login.clone().unwrap_or_default(),
        me: signed.me,
        token: Token::new(signed.token),
    }))
}

async fn with_key(server: &Server, given: Option<String>) -> Result<Option<Entered>> {
    let key = match given {
        Some(key) => {
            note(
                "The key is now in the shell history. Next time pass --with-api-key with no value \
                 and give the key on stdin.",
            );
            key
        }
        None => typed_key().await?,
    };
    let key = key.trim().to_owned();
    if key.is_empty() {
        return Err(Fail::usage("no API key was given on stdin").into());
    }
    let token = Token::new(key);
    let link = remote(server.clone(), Some(token.clone()))?;
    match link.get::<Me>("/api/v1/me").await {
        Ok(me) => Ok(Some(Entered {
            me,
            token,
            login: String::new(),
        })),
        Err(RemoteError::NoKey(_)) => {
            complain("the server did not accept this key; it may be revoked or expired");
            Ok(None)
        }
        Err(error) => {
            complain(&said(&error, server));
            Ok(None)
        }
    }
}

async fn typed_key() -> Result<String> {
    if io::stdin().is_terminal() {
        return match hidden("API key: ").await {
            Answer::Typed(key) => Ok(key),
            Answer::Cancelled => Err(Fail::usage("cancelled").into()),
            Answer::Nobody => Err(Fail::usage("give the API key on stdin").into()),
        };
    }
    let mut key = String::new();
    io::stdin()
        .take(4096)
        .read_to_string(&mut key)
        .context("cannot read the key from stdin")?;
    Ok(key)
}

fn needs_terminal() -> anyhow::Error {
    Fail::usage(
        "there is no terminal to ask for a password; use --with-api-key, or set APIVO_TOKEN and \
         APIVO_SERVER",
    )
    .into()
}

fn typed(answer: Answer) -> Result<String> {
    match answer {
        Answer::Typed(text) => Ok(text),
        Answer::Cancelled => Err(Fail::usage("cancelled").into()),
        Answer::Nobody => Err(needs_terminal()),
    }
}

async fn with_password(link: &Remote, name: Option<&str>) -> Result<Option<Entered>> {
    let login = typed(line("Username: ").await)?.trim().to_owned();
    let password = typed(hidden("Password: ").await)?;
    if password.starts_with("s1p_") {
        return Err(Fail::usage(format!(
            "that is a one-time code. Choose your password in {APP_NAME} first, then sign in here"
        ))
        .into());
    }
    let mut asked = Login {
        login,
        password,
        client: ClientKind::Cli,
        name: name.map_or_else(
            || format!("{APP_NAME} CLI ({})", std::env::consts::OS),
            str::to_owned,
        ),
        stay: true,
        code: None,
    };
    loop {
        let error = match link.login(&asked).await {
            Ok(SignedIn { token, me, .. }) => {
                return Ok(Some(Entered {
                    me,
                    token: Token::new(token),
                    login: asked.login,
                }));
            }
            Err(error) => error,
        };
        match &error {
            // Asked for once; a wrong one ends the command, like a wrong password.
            RemoteError::Refused(refusal)
                if refusal.code == ErrorCode::Confirm && asked.code.is_none() =>
            {
                asked.code = Some(typed(line("Two-factor code: ").await)?);
            }
            RemoteError::NoKey(_) => {
                complain("wrong username or password");
                return Ok(None);
            }
            error => {
                complain(&error.to_string());
                return Ok(None);
            }
        }
    }
}

fn keep(known: &Known, id: &str, server: &Server, entered: &Entered) -> Result<()> {
    let row = RemoteRow {
        id: id.to_owned(),
        address: server.address.to_string(),
        pin: server.pin.map(|pin| pin.to_vec()),
        name: server.address.host_str().unwrap_or_default().to_owned(),
    };
    // One sign-in per server: the earlier one of this program is forgotten.
    for old in known.db.sessions(CLIENT)? {
        if old.remote == row.id {
            known.db.remove_session(&old.remote, &old.account, CLIENT)?;
        }
    }
    known.db.save_remote(&row)?;
    let session = SessionRow {
        remote: row.id,
        account: entered.me.account.id.clone(),
        client: CLIENT.into(),
        login: entered.login.clone(),
        name: entered.me.account.name.clone(),
        at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .and_then(|since| i64::try_from(since.as_millis()).ok())
            .unwrap_or_default(),
    };
    let key = known.db.key().context("cannot keep the sign-in")?;
    known
        .db
        .save_session(key, &session, entered.token.reveal())?;
    Ok(())
}
