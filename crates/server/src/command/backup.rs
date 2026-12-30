//! `backup`, `check-backup` and `restore`.

use std::{
    fs::File,
    io::{self, IsTerminal as _, Write as _},
    path::{Path, PathBuf, absolute},
};

use serde_json::json;

use super::{ask, folder, read_password, run_command, typed, typed_once};
use crate::{
    clock::{Clock, utc},
    config::Config,
    door::error::Trouble,
    ops::{
        backup, check,
        kept::Shelf,
        record,
        restore::{self, Asked, Restored},
        sealed,
    },
};

const WHO_CAN_READ: &str = "Whoever has this file can read the team's collections. Passwords, \
                            sign-in keys and sealed secrets cannot be read from it.";

pub async fn backup(data: &Path, to: Option<PathBuf>, json: bool) -> Result<String, Trouble> {
    if !super::is_set_up(data)? {
        return Err(Trouble::conflict(
            "there is no server in the data folder yet",
        ));
    }
    let now = Clock::default().now();
    let shelf = Shelf::of(data, &Config::load(data)?)?;
    let to_output = to.as_deref() == Some(Path::new("-"));
    let target = match to {
        // Hidden and unfinished by name, so it is never taken for one of the nightly backups.
        Some(_) if to_output => shelf.folder.join(shelf.passing_name()?),
        Some(file) => file,
        None => shelf.folder.join(shelf.name_at(now)),
    };
    let data_dir = data.to_owned();
    let data = data.to_owned();
    let made = blocking(move || backup::make(&data, &target, now)).await?;
    if to_output {
        let file = File::open(&made.path);
        std::fs::remove_file(&made.path)?;
        let mut out = io::stdout().lock();
        io::copy(&mut file?, &mut out)?;
        out.flush()?;
        // Piped to another machine, which is the point of asking for standard output.
        record::mark_left(&data_dir, now)?;
        return Ok(String::new());
    }
    let path = absolute(&made.path)?;
    if json {
        return Ok(json!({
            "file": path,
            "bytes": made.bytes,
            "files": made.files,
            "keys": made.sealed,
        })
        .to_string());
    }
    let mut text = format!(
        "Backup written: {} ({} KB)\n{WHO_CAN_READ}",
        path.display(),
        made.bytes >> 10
    );
    if !made.sealed {
        text += &format!(
            "\nIt holds no server keys, because this server has no recovery code yet. Make one \
             with: {}",
            typed(&data_dir, "recovery-code")
        );
    }
    Ok(text)
}

pub async fn check_backup(file: PathBuf, code_stdin: bool, json: bool) -> Result<String, Trouble> {
    let code = code_stdin.then(read_password).transpose()?;
    let tried = code.is_some();
    let manifest = blocking(move || check::check(&file, code.as_deref())).await?;
    if json {
        return Ok(serde_json::to_string(&manifest)?);
    }
    let mut text = format!(
        "This backup is sound: {} files, made {} by apivo-server {}.",
        manifest.files.len(),
        utc(manifest.at),
        manifest.version
    );
    if tried {
        text += "\nThe recovery code opens its keys.";
    }
    Ok(text)
}

pub async fn restore(
    data: PathBuf,
    file: PathBuf,
    code_stdin: bool,
    revoke_keys: bool,
    paused: bool,
) -> Result<String, Trouble> {
    // Before anything is written there or its permissions change.
    folder::holds_only_ours(&data, Some(&file))?;
    let code = match code_stdin {
        true => Some(read_password()?),
        false if io::stdin().is_terminal() => {
            let typed = ask::hidden("Recovery code (press Enter if you do not have it): ").await?;
            (!typed.trim().is_empty()).then_some(typed)
        }
        false => None,
    };
    let asked = Asked {
        data: data.clone(),
        file,
        code,
        revoke_keys,
        paused,
    };
    let now = Clock::default().now();
    let restored = blocking(move || restore::restore(&asked, now)).await?;
    Ok(report(&data, &restored))
}

fn report(data: &Path, restored: &Restored) -> String {
    let mut text = format!(
        "Restored the backup of {} into {}.\nEvery session has ended: everyone signs in again.\n",
        utc(restored.made_at),
        data.display()
    );
    let mut list = |title: &str, lines: Vec<String>| {
        if !lines.is_empty() {
            text += &format!("\n{title}\n  {}\n", lines.join("\n  "));
        }
    };
    list(
        "Removed after the backup was made? These people can sign in again:",
        restored
            .people
            .iter()
            .map(|(login, name)| format!("{login} ({name})"))
            .collect(),
    );
    list(
        "And these API keys work again:",
        restored
            .keys
            .iter()
            .map(|(name, owner)| format!("{name} (of {owner})"))
            .collect(),
    );
    list(
        "These secrets have to be entered again:",
        restored.secrets.clone(),
    );
    list(
        "server.yaml names these files, which a backup does not hold. Put them there before \
         starting the server:",
        restored.missing.clone(),
    );
    if let Some(code) = &restored.new_code {
        text += &format!(
            "\nNo recovery code was given, so the server has new keys: two-factor sign-in is off for \
             everyone, and the apps have to connect with the new invite link.\nNew recovery code: {code}\n"
        );
    }
    if restored.new_certificate {
        text += "\nThe recovery code is older than the server's certificate, so the server has a new \
                 certificate: the apps have to connect with the new invite link. The code stays the \
                 same.\n";
    }
    text += &format!(
        "\nAddress: {}\nInvite link: {}\nIf this machine has another address, change address in \
         server.yaml, then get a new link with: {}\n",
        restored.address,
        restored.invite.link,
        typed_once(data, "invite")
    );
    text += &format!("\nRun the server with: {}", run_command(data));
    text
}

pub async fn recovery_code(data: &Path) -> Result<String, Trouble> {
    if !super::is_set_up(data)? {
        return Err(Trouble::conflict(
            "there is no server in the data folder yet",
        ));
    }
    let data = data.to_owned();
    let code = blocking(move || sealed::write(&data)).await?;
    Ok(format!(
        "Recovery code: {code}\nWrite it down or put it in your password manager. It is shown only now.\n\
         It opens the backups made from now on. Earlier backups still open with the code that was \
         current when they were made."
    ))
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Trouble> + Send + 'static,
) -> Result<T, Trouble> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| Trouble::Internal(error.to_string()))?
}
