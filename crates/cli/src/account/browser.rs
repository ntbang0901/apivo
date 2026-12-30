//! Sign-in through the browser, for a machine someone is sitting at and a server whose certificate
//! the machine trusts.

use std::{
    io::{self, IsTerminal},
    process::{Command, Stdio},
    time::Duration,
};

use anyhow::{Context, Result};
use apivo_core::APP_NAME;
use apivo_remote::{Browser, Remote, Server};
use apivo_wire::{ClientKind, Hello, SignedIn};
use tokio::time::timeout;

use crate::{complain, note};

/// Long enough to find the password and the phone.
const PATIENCE: Duration = Duration::from_secs(5 * 60);

/// A page on a certificate the machine does not trust would teach people to click past the
/// browser's warning, so that sign-in is typed here instead.
pub fn is_usable(server: &Server, hello: &Hello) -> bool {
    server.pin.is_none()
        && hello.sign_in.iter().any(|way| way == "browser")
        && io::stderr().is_terminal()
        && has_screen()
}

fn has_screen() -> bool {
    let set = |name: &str| std::env::var_os(name).is_some_and(|value| !value.is_empty());
    if set("BROWSER") {
        return true;
    }
    // Over SSH the browser would open on the other machine, or not at all.
    !set("SSH_CONNECTION")
        && (cfg!(any(target_os = "macos", windows)) || set("DISPLAY") || set("WAYLAND_DISPLAY"))
}

/// Starts the program that shows web pages. It is not waited for.
fn open(url: &str) -> io::Result<()> {
    let mut command = match std::env::var_os("BROWSER").filter(|value| !value.is_empty()) {
        Some(browser) => Command::new(browser),
        None if cfg!(target_os = "macos") => Command::new("/usr/bin/open"),
        None if cfg!(windows) => {
            let mut command = Command::new("rundll32");
            command.arg("url.dll,FileProtocolHandler");
            command
        }
        None => Command::new("xdg-open"),
    };
    command
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(drop)
}

/// `None` after saying why nobody got signed in.
pub async fn sign_in(
    link: &Remote,
    server: &Server,
    name: Option<&str>,
) -> Result<Option<SignedIn>> {
    let name = name.map_or_else(
        || format!("{APP_NAME} CLI ({})", std::env::consts::OS),
        str::to_owned,
    );
    let waiting = Browser::start(server, ClientKind::Cli, &name)
        .await
        .context("cannot wait for the browser")?;
    note(&format!(
        "Sign in in your browser. If it does not open, go to this address on this machine:\n{}",
        waiting.url()
    ));
    if let Err(error) = open(waiting.url()) {
        note(&format!("The browser could not be started: {error}"));
    }
    let Ok(asked) = timeout(PATIENCE, waiting.back()).await else {
        complain("nobody signed in within 5 minutes");
        return Ok(None);
    };
    let asked = asked.context("cannot hear the browser")?;
    match link.token(&asked).await {
        Ok(signed) => Ok(Some(signed)),
        Err(error) => {
            complain(&error.to_string());
            Ok(None)
        }
    }
}
