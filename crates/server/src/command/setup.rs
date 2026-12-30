//! Turns an empty folder into a server with an owner. `serve` does not open the port without an
//! owner, so a stranger can never get in first and become the owner.

use std::{
    io::IsTerminal as _,
    net::{IpAddr, SocketAddr},
    path::{PathBuf, absolute},
};

use apivo_local::{FileKey, KeySource};
use rusqlite::params;

use super::{
    args::SetupArgs,
    compose_service,
    folder::{self, is_set_up},
    interview::interview,
    read_password, settings, typed, typed_once,
};
use crate::{
    account::{self, NewAccount, login, password},
    audit,
    clock::Clock,
    config::TlsMode,
    data::{Store, open},
    door::error::Trouble,
    invite::Invite,
    ops::sealed,
    random, tls,
};

#[derive(Default)]
pub struct Options {
    pub data: PathBuf,
    pub login: String,
    pub password: String,
    pub name: Option<String>,
    pub team: Option<String>,
    pub listen: Option<SocketAddr>,
    pub address: Option<String>,
    pub tls: Option<TlsMode>,
    pub certificate: Option<PathBuf>,
    pub key: Option<PathBuf>,
    pub trusted_proxies: Vec<IpAddr>,
}

/// What the person setting up the server needs to pass on to others.
#[derive(Debug)]
pub struct Made {
    pub address: String,
    pub listen: SocketAddr,
    /// Behind a proxy, with no proxy declared.
    pub proxy_unnamed: bool,
    /// Empty when the proxy handles TLS.
    pub fingerprint: Option<String>,
    pub invite: String,
    pub account: String,
    pub team: String,
    /// Opens the server's keys in a backup. Shown once and kept nowhere.
    pub recovery: String,
}

/// Refuses a folder that cannot become a new server.
pub(super) fn check_free(data: &std::path::Path) -> Result<(), Trouble> {
    if is_set_up(data)? {
        return Err(Trouble::conflict(
            "this folder already holds a server's data; it will not be overwritten",
        ));
    }
    Ok(())
}

pub async fn setup(mut options: Options) -> Result<Made, Trouble> {
    let data = options.data.clone();
    check_free(&data)?;
    let login = account::new_login(&options.login)?;
    password::check_policy("password", &options.password, &login)?;
    // `serve` often runs from another folder.
    for file in [&mut options.certificate, &mut options.key]
        .into_iter()
        .flatten()
    {
        *file = absolute(&*file)?;
    }
    let config = settings::of(&options)?;
    // A failure has to happen before anything is written, so the flags can be fixed and the command
    // rerun.
    folder::check(&data)?;
    if let (Some(certificate), Some(key)) = (&config.certificate, &config.key) {
        tls::check(certificate, key)?;
    }
    open::private_dir(&data).map_err(|error| {
        Trouble::invalid(format!("could not create {}: {error}", data.display()))
    })?;
    settings::write(&options, &data)?;
    FileKey(data.join("key"))
        .key()
        .map_err(|error| Trouble::Internal(error.to_string()))?;
    if config.tls == TlsMode::SelfSigned {
        tls::ensure_own(&data)?;
    }
    let recovery = sealed::write(&data)?;
    let invite = Invite::of(&data, &config)?;
    let phc = password::hash(options.password).await?;
    let store = Store::open(&data, Clock::default(), Box::new(|_| {}))?;
    let team = random::hex_id::<12>()?;
    let team_name = written(options.team).unwrap_or_else(|| "Team".into());
    let name = written(options.name).unwrap_or_else(|| options.login.trim().into());
    let made_team = team.clone();
    // The account is written last, in one transaction: if interrupted, it can simply be run again.
    let account = store
        .writer
        .run(move |tx| {
            tx.db.execute(
                "INSERT INTO team (id, name) VALUES (?1, ?2)",
                params![made_team, team_name],
            )?;
            let new = NewAccount {
                kind: "person",
                team: Some(&made_team),
                login: Some(&login),
                name: &name,
            };
            let id = account::create(tx.db, tx.now, &new)?;
            login::set_password(tx.db, tx.now, &id, &phc, None)?;
            tx.db.execute(
                "INSERT INTO role_grant (holder, scope, role, owner, at)
                 VALUES (?1, 'server', 'superAdmin', ?1, ?2)",
                params![id, tx.now],
            )?;
            audit::write(
                tx.db,
                tx.now,
                &audit::Entry {
                    team: Some(&made_team),
                    actor: Some(&id),
                    act: "server.setup",
                    place: "server",
                    ..audit::Entry::default()
                },
            )?;
            Ok(id)
        })
        .await?;
    Ok(Made {
        address: config.address(),
        listen: config.listen,
        proxy_unnamed: config.tls == TlsMode::Proxy && config.trusted_proxies.is_empty(),
        fingerprint: invite.fingerprint,
        invite: invite.link,
        account,
        team,
        recovery,
    })
}

pub(super) fn recovery_words(code: &str) -> String {
    format!(
        "\nRecovery code: {code}\nWrite it down or put it in your password manager. It is shown only now. \
         Without it, restoring a backup on another machine turns everyone's two-factor sign-in off.\n"
    )
}

/// Trims a name; an empty one counts as not given.
fn written(name: Option<String>) -> Option<String> {
    name.map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
}

/// The flags, then what the environment sets, then what the person at the terminal answers.
async fn asked_for(data: PathBuf, asked: SetupArgs) -> Result<Options, Trouble> {
    let mut options = Options {
        data: data.clone(),
        login: asked.login.unwrap_or_default(),
        password: String::new(),
        name: asked.name,
        team: asked.team,
        listen: asked.listen,
        address: asked.address,
        tls: asked.tls,
        certificate: asked.certificate,
        key: asked.key,
        trusted_proxies: asked.trusted_proxy,
    };
    let at_terminal = !asked.password_stdin && std::io::stdin().is_terminal();
    if !at_terminal && !asked.password_stdin {
        return Err(Trouble::invalid(
            "there is no terminal to ask on; pass --login and --password-stdin",
        ));
    }
    if !at_terminal && options.login.is_empty() {
        return Err(Trouble::invalid("--password-stdin also needs --login"));
    }
    // Before any question, so nobody answers them all for a folder that cannot be used.
    check_free(&data)?;
    folder::check(&data)?;
    let has_settings = data.join(crate::config::FILE).exists();
    if !has_settings && options.listen.is_none() {
        options.listen = listen_from_environment()?;
    }
    if at_terminal {
        interview(&mut options, has_settings).await?;
    } else {
        options.password = read_password()?;
    }
    Ok(options)
}

/// `APIVO_SERVER_LISTEN`: inside a container every address has to be listened on, and only the
/// ports the container publishes get through.
fn listen_from_environment() -> Result<Option<SocketAddr>, Trouble> {
    let Some(value) = apivo_core::env_var("SERVER_LISTEN") else {
        return Ok(None);
    };
    let value = value.to_string_lossy();
    value
        .parse()
        .map(Some)
        .map_err(|_| Trouble::invalid(format!("APIVO_SERVER_LISTEN must be IP:PORT, not {value}")))
}

pub async fn from_command(data: PathBuf, asked: SetupArgs) -> Result<String, Trouble> {
    let options = asked_for(data.clone(), asked).await?;
    let made = setup(options).await?;
    let mut text = format!(
        "Setup finished in {}.\n\nAddress: {}\n",
        data.display(),
        made.address
    );
    if let Some(pin) = &made.fingerprint {
        text += &format!("Certificate fingerprint: {pin}\n");
    }
    text += &format!("Invite link: {}\n", made.invite);
    text += &recovery_words(&made.recovery);
    if made.proxy_unnamed {
        text += &format!(
            "\nNo proxy is declared, so the server sees everyone at one address: when one person mistypes a password many times, \
                 the whole team has to wait. Have the proxy set the X-Forwarded-For header, then add this line to server.yaml\n\
                 trustedProxies: [{}]\n",
            made.listen.ip()
        );
    } else if made.listen.ip().is_loopback() && made.fingerprint.is_some() {
        text += &format!(
            "\nThe server only listens on this machine. To let other machines in, change listen and address in server.yaml, \
                 then get a new invite link with: {}\n",
            typed(&data, "invite")
        );
    }
    text += &format!(
        "\nAdd each teammate with: {}",
        typed(&data, "member add <NAME>")
    );
    let run = match compose_service() {
        Some(_) => "docker compose up -d".to_owned(),
        None => typed_once(&data, "serve"),
    };
    text += &format!("\nRun the server with: {run}");
    Ok(text)
}
