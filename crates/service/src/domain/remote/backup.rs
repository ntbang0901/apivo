//! Copies of a server's backups on this machine: one when asked, and one a day while the app runs.

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use apivo_local::{BackupPull, now};
use apivo_remote::{Piece, Remote, RemoteError, Token};
use apivo_wire::{ErrorCode, NewKey};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;
use ts_rs::TS;

use super::{
    ServerId,
    account::signed,
    connect::{connect, server_of},
    encode, failure,
    upkeep::{self, is_missing},
};
use crate::{ApiError, App, AppEvent, ctx::Ctx, route::Route};

const PATH: &str = "/api/v1/server/backup";
const HOUR: i64 = 60 * 60 * 1000;
const DAY: i64 = 24 * HOUR;
/// The server backs up every night, so an older newest one means it stopped doing that.
const OLD: i64 = 26 * HOUR;
const WAKE: Duration = Duration::from_secs(600);
const MOST_KEPT: u32 = 365;

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("remote.backupCopies", copies),
        Route::new("remote.keepBackupCopies", keep),
        Route::new("remote.stopBackupCopies", stop),
        Route::new("remote.copyBackupNow", copy_now),
        Route::new("remote.downloadBackup", download),
    ]
}

/// The daily copies of one server, as this machine has them set up.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct BackupCopies {
    folder: String,
    keep: u32,
    #[ts(type = "number | null")]
    done_at: Option<i64>,
    /// Name of the newest copy written here.
    file: Option<String>,
    /// Why the last try brought nothing.
    error: Option<String>,
    /// The server takes the key no more, so nothing comes until it is turned on again.
    stopped: bool,
}

impl From<BackupPull> for BackupCopies {
    fn from(pull: BackupPull) -> Self {
        Self {
            folder: pull.folder,
            keep: pull.keep,
            done_at: pull.done_at,
            file: pull.files.last().cloned(),
            error: pull.error,
            stopped: pull.stopped,
        }
    }
}

enum Missed {
    /// Trying again cannot help.
    Stopped(String),
    Failed(String),
}

impl From<RemoteError> for Missed {
    fn from(error: RemoteError) -> Self {
        let refused = |code| matches!(&error, RemoteError::Refused(said) if said.code == code);
        if matches!(error, RemoteError::NoKey(_)) || refused(ErrorCode::Forbidden) {
            Self::Stopped(
                "the server no longer takes the key for this: it was revoked or has expired".into(),
            )
        } else if is_missing(&error) {
            Self::Failed("the server has no backup to copy".into())
        } else {
            Self::Failed(error.to_string())
        }
    }
}

fn unwritable(error: std::io::Error) -> Missed {
    Missed::Failed(format!("the copy could not be written: {error}"))
}

/// The server chooses the name of a file written on this machine, so only a plain one passes.
fn is_backup_name(name: &str) -> bool {
    name.starts_with("apivo-")
        && name.ends_with(".apivobackup")
        && name.len() < 100
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_'))
}

fn named(name: &str) -> String {
    format!("{PATH}?name={name}")
}

/// The first piece of the newest backup, asking the server for a new one when its newest is old.
async fn newest(remote: &Remote) -> Result<Piece, RemoteError> {
    let found = remote.piece(PATH, 0).await;
    let stale = match &found {
        Ok(piece) => piece.made_at.is_some_and(|at| now() - at > OLD),
        Err(error) => is_missing(error),
    };
    if !stale {
        return found;
    }
    match upkeep::make(remote).await {
        Ok(made) if is_backup_name(&made.name) => remote.piece(&named(&made.name), 0).await,
        Ok(_) => Err(RemoteError::Broken),
        // One was asked for not long ago: the one there is will do.
        Err(RemoteError::Later(_)) if found.is_ok() => found,
        Err(error) => Err(error),
    }
}

/// Writes the whole file, of which `first` is the start, into a private file in `folder`.
async fn fetch(
    remote: &Remote,
    first: Piece,
    folder: &Path,
) -> Result<tempfile::NamedTempFile, Missed> {
    let part = tempfile::Builder::new()
        .prefix(".apivo-")
        .suffix(".part")
        .tempfile_in(folder)
        .map_err(unwritable)?;
    let mut file = tokio::fs::File::from_std(part.reopen().map_err(unwritable)?);
    let (total, name) = (first.total, first.name.clone());
    let mut piece = first;
    let mut written = 0;
    loop {
        if piece.total != total || piece.name != name {
            return Err(RemoteError::Broken.into());
        }
        file.write_all(&piece.bytes).await.map_err(unwritable)?;
        written += piece.bytes.len() as u64;
        if written >= total || piece.bytes.is_empty() {
            break;
        }
        piece = remote.piece(&named(&name), written).await?;
    }
    if written != total {
        return Err(Missed::Failed("the copy came out incomplete".into()));
    }
    file.sync_all().await.map_err(unwritable)?;
    Ok(part)
}

/// A name in `folder` that no file has.
fn free_name(folder: &Path, name: &str) -> String {
    let stem = name.trim_end_matches(".apivobackup");
    let mut free = name.to_owned();
    let mut count = 1;
    while folder.join(&free).exists() {
        count += 1;
        free = format!("{stem}-{count}.apivobackup");
    }
    free
}

/// Whether `free_name` made this name for the server's file `name`.
fn is_copy_of(kept: &str, name: &str) -> bool {
    let rest = kept
        .strip_prefix(name.trim_end_matches(".apivobackup"))
        .and_then(|rest| rest.strip_suffix(".apivobackup"));
    rest.is_some_and(|rest| {
        rest.is_empty()
            || rest
                .strip_prefix('-')
                .is_some_and(|count| count.parse::<u32>().is_ok())
    })
}

/// Puts the newest backup into the folder, then removes the oldest copies beyond what is kept.
async fn copy(remote: &Remote, pull: &mut BackupPull) -> Result<(), Missed> {
    let folder = PathBuf::from(&pull.folder);
    if !folder.is_dir() {
        let place = folder.display();
        return Err(Missed::Failed(format!("the folder {place} is not there")));
    }
    let first = newest(remote).await?;
    if !is_backup_name(&first.name) {
        return Err(RemoteError::Broken.into());
    }
    // Its own copy may have another name, when a file of someone else already had this one.
    let own = pull
        .files
        .iter()
        .filter(|kept| is_copy_of(kept, &first.name));
    let is_there = own.chain([&first.name]).any(|name| {
        std::fs::metadata(folder.join(name)).is_ok_and(|there| there.len() == first.total)
    });
    if is_there {
        return Ok(());
    }
    let server_name = first.name.clone();
    let part = fetch(remote, first, &folder).await?;
    let name = free_name(&folder, &server_name);
    part.persist_noclobber(folder.join(&name))
        .map_err(|error| unwritable(error.error))?;
    pull.files.retain(|kept| *kept != name);
    pull.files.push(name);
    // Only files written here: the folder may hold other things, other servers' copies included.
    while pull.files.len() > pull.keep.max(1) as usize {
        let oldest = pull.files.remove(0);
        if is_backup_name(&oldest) {
            let _ = std::fs::remove_file(folder.join(oldest));
        }
    }
    Ok(())
}

/// One try for one server, noted down however it went.
async fn run(app: &App, server: &str) -> Result<(), ApiError> {
    let _one = app.copying().lock().await;
    let Some(mut pull) = app.db().backup_pull(server)? else {
        return Ok(());
    };
    if pull.stopped {
        return Ok(());
    }
    let row = app.db().remotes()?.into_iter().find(|row| row.id == server);
    let Some(row) = row else {
        return Ok(());
    };
    let token = app.db().backup_token(app.key()?, server)?;
    let remote = Remote::new(
        app.sync().client(app)?,
        server_of(row)?,
        token.map(Token::new),
    );
    pull.tried_at = Some(now());
    match copy(&remote, &mut pull).await {
        Ok(()) => (pull.done_at, pull.error) = (pull.tried_at, None),
        Err(Missed::Failed(why)) => pull.error = Some(why),
        Err(Missed::Stopped(why)) => (pull.error, pull.stopped) = (Some(why), true),
    }
    app.db().record_backup_pull(&pull)?;
    app.emit(None, AppEvent::RemotesChanged);
    Ok(())
}

fn due(pull: &BackupPull, now: i64) -> bool {
    !pull.stopped
        && pull.tried_at.is_none_or(|at| now - at >= HOUR)
        && pull.done_at.is_none_or(|at| now - at >= DAY)
}

impl App {
    /// Copies server backups to this machine for as long as the app runs. Call it inside tokio.
    pub fn keep_backup_copies(&self) {
        let app = self.downgrade();
        tokio::spawn(async move {
            loop {
                let Some(app) = app.upgrade() else { return };
                let pulls = app.db().backup_pulls().unwrap_or_default();
                for pull in pulls.iter().filter(|pull| due(pull, now())) {
                    if let Err(error) = run(&app, &pull.remote).await {
                        let said = crate::diary::scrub(&error.message);
                        app.diary().note(&format!("backup copy: {said}"));
                    }
                }
                // Does not hold the app while waiting, so it can close.
                drop(app);
                tokio::time::sleep(WAKE).await;
            }
        });
    }
}

async fn copies(ctx: Ctx, params: ServerId) -> Result<Option<BackupCopies>, ApiError> {
    Ok(ctx.db().backup_pull(&params.server)?.map(Into::into))
}

#[derive(Deserialize, TS)]
struct KeepCopies {
    server: String,
    folder: String,
    keep: u32,
}

fn machine_name() -> String {
    #[cfg(unix)]
    let name = rustix::system::uname()
        .nodename()
        .to_string_lossy()
        .into_owned();
    #[cfg(not(unix))]
    let name = std::env::var("COMPUTERNAME").unwrap_or_default();
    // Without the domain a network adds, such as `.local`.
    let name: String = name
        .split('.')
        .next()
        .unwrap_or("")
        .chars()
        .take(50)
        .collect();
    match name.is_empty() {
        true => "this computer".to_owned(),
        false => name,
    }
}

/// A key that can do nothing but make and download backups, so it can stay on this machine.
async fn new_key(remote: &Remote) -> Result<NewKey, RemoteError> {
    let mut asked = json!({
        "name": format!("Backups to {}", machine_name()),
        "limits": { "acts": "backup" },
        "days": null,
    });
    match remote.post("/api/v1/keys", &asked).await {
        // The team limits how long keys live: take the longest it gives.
        Err(RemoteError::Refused(said)) if said.code != ErrorCode::Confirm => {
            if let Some(asked) = asked.as_object_mut() {
                asked.remove("days");
            }
            remote.post("/api/v1/keys", &asked).await
        }
        made => made,
    }
}

async fn revoke(remote: &Remote, key: &str) -> bool {
    let path = format!("/api/v1/keys/{}", encode(key));
    remote.delete::<Value>(&path).await.is_ok()
}

/// Turns the daily copies on, or changes where they go.
async fn keep(ctx: Ctx, params: KeepCopies) -> Result<BackupCopies, ApiError> {
    let folder = Path::new(&params.folder);
    if !folder.is_absolute() || !folder.is_dir() {
        return Err(ApiError::refused(
            "choose a folder that exists on this computer",
        ));
    }
    if !(1..=MOST_KEPT).contains(&params.keep) {
        return Err(ApiError::refused("keep between 1 and 365 copies"));
    }
    let old = ctx.db().backup_pull(&params.server)?;
    let same_folder = old.as_ref().is_some_and(|old| old.folder == params.folder);
    let mut pull = BackupPull {
        remote: params.server.clone(),
        folder: params.folder,
        keep: params.keep,
        key_id: String::new(),
        files: Vec::new(),
        tried_at: None,
        done_at: None,
        error: None,
        stopped: false,
    };
    if let Some(old) = &old
        && same_folder
    {
        (pull.files, pull.done_at) = (old.files.clone(), old.done_at);
    }
    match &old {
        Some(old) if !old.stopped => {
            pull.key_id.clone_from(&old.key_id);
            ctx.db().change_backup_pull(&pull)?;
        }
        _ => {
            let remote = signed(&ctx, &params.server)?;
            let made = new_key(&remote).await.map_err(failure)?;
            if let Some(old) = &old {
                revoke(&remote, &old.key_id).await;
            }
            pull.key_id = made.key.id;
            let key = ctx.app.key()?;
            ctx.db().start_backup_pull(key, &pull, &made.token)?;
        }
    }
    ctx.app.emit(None, AppEvent::RemotesChanged);
    let (app, server) = (ctx.app.clone(), params.server);
    tokio::spawn(async move {
        if let Err(error) = run(&app, &server).await {
            let said = crate::diary::scrub(&error.message);
            app.diary().note(&format!("backup copy: {said}"));
        }
    });
    Ok(pull.into())
}

#[derive(Serialize, TS)]
struct StoppedCopies {
    /// `false`: the server could not be told, so the key is still listed there.
    revoked: bool,
}

async fn stop(ctx: Ctx, params: ServerId) -> Result<StoppedCopies, ApiError> {
    let mut revoked = true;
    if let Some(pull) = ctx.db().backup_pull(&params.server)? {
        revoked = match connect(&ctx.app, &params.server) {
            Ok((remote, _)) => revoke(&remote, &pull.key_id).await,
            Err(_) => false,
        };
        ctx.db().remove_backup_pull(&params.server)?;
        ctx.app.emit(None, AppEvent::RemotesChanged);
    }
    Ok(StoppedCopies { revoked })
}

/// Signing out ends what this machine may do on the server, its backup key included. The settings
/// stay, so the next sign-in shows that the copies stopped.
pub(super) async fn sign_out(app: &App, server: &str) -> Result<(), ApiError> {
    let Some(mut pull) = app.db().backup_pull(server)? else {
        return Ok(());
    };
    if pull.stopped {
        return Ok(());
    }
    pull.error = Some("you signed out of this server, so the daily copies stopped".into());
    pull.stopped = true;
    // Said first, or a copy under way would find the key gone and say that instead.
    app.db().record_backup_pull(&pull)?;
    if let Ok((remote, _)) = connect(app, server) {
        revoke(&remote, &pull.key_id).await;
    }
    Ok(())
}

async fn copy_now(ctx: Ctx, params: ServerId) -> Result<Option<BackupCopies>, ApiError> {
    run(&ctx.app, &params.server).await?;
    copies(ctx, params).await
}

#[derive(Deserialize, TS)]
struct DownloadBackup {
    server: String,
    /// The file to write. One already there is replaced: the dialog that chose it has asked.
    path: String,
    /// A particular backup on the server; the newest when left out.
    #[ts(optional)]
    name: Option<String>,
}

#[derive(Serialize, TS)]
struct Downloaded {
    path: String,
    #[ts(type = "number")]
    bytes: u64,
}

async fn download(ctx: Ctx, params: DownloadBackup) -> Result<Downloaded, ApiError> {
    let target = PathBuf::from(&params.path);
    let folder = target.parent().filter(|folder| folder.is_dir());
    let (true, Some(folder)) = (target.is_absolute(), folder) else {
        return Err(ApiError::refused(
            "choose a folder that exists on this computer",
        ));
    };
    let remote = signed(&ctx, &params.server)?;
    let first = match &params.name {
        Some(name) if is_backup_name(name) => remote.piece(&named(name), 0).await,
        Some(_) => return Err(ApiError::refused("that is not the name of a backup")),
        None => newest(&remote).await,
    }
    .map_err(failure)?;
    let bytes = first.total;
    let part = fetch(&remote, first, folder)
        .await
        .map_err(|missed| match missed {
            Missed::Stopped(why) | Missed::Failed(why) => ApiError::refused(why),
        })?;
    part.persist(&target).map_err(|error| {
        ApiError::refused(format!("the copy could not be written: {}", error.error))
    })?;
    Ok(Downloaded {
        path: params.path,
        bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pull() -> BackupPull {
        BackupPull {
            remote: "r".into(),
            folder: "/copies".into(),
            keep: 7,
            key_id: "k".into(),
            files: Vec::new(),
            tried_at: None,
            done_at: None,
            error: None,
            stopped: false,
        }
    }

    #[test]
    fn a_copy_is_due_once_a_day_and_a_failed_one_again_after_an_hour() {
        let now = 100 * DAY;
        assert!(due(&pull(), now));
        let done = |ago| BackupPull {
            tried_at: Some(now - ago),
            done_at: Some(now - ago),
            ..pull()
        };
        assert!(!due(&done(DAY - 1), now));
        assert!(due(&done(DAY), now));
        let failed = |ago| BackupPull {
            tried_at: Some(now - ago),
            ..pull()
        };
        assert!(!due(&failed(HOUR - 1), now));
        assert!(due(&failed(HOUR), now));
        let stopped = BackupPull {
            stopped: true,
            ..pull()
        };
        assert!(!due(&stopped, now));
    }

    #[test]
    fn a_server_cannot_choose_where_a_file_is_written() {
        assert!(is_backup_name("apivo-20261230-030000.apivobackup"));
        for name in [
            "../apivo-20261230-030000.apivobackup",
            "apivo-/x.apivobackup",
            "apivo-\\x.apivobackup",
            ".bashrc",
            "apivo-x.sh",
        ] {
            assert!(!is_backup_name(name), "{name}");
        }
    }
}
