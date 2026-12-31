//! What the owner sees and does from the app. Every route asks for a right only the server's owner
//! has, or a key made for backups alone.

use std::{
    io::SeekFrom,
    sync::{PoisonError, atomic::Ordering},
};

use apivo_access::{Pass, need};
use apivo_wire::{BackupFile, ServerSettings, ServerStatus};
use axum::{
    body::Body,
    extract::Request,
    http::{Method, StatusCode, header},
    response::{IntoResponse, Response},
};
use futures_util::stream;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncSeekExt};

use super::{
    backup,
    heartbeat::Heartbeat,
    kept::Shelf,
    record,
    settings::{self, Change},
    status::{Look, facts, gather},
};
use crate::{
    account::me::Nothing,
    app::App,
    audit,
    clock::HOUR,
    data::clean::would_forget,
    door::{Call, Endpoint, Target, error::Trouble},
};

const PIECE: usize = 256 * 1024;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        Endpoint::key(
            Method::GET,
            "/api/v1/server/status",
            Target::Server,
            "How the server is doing: disk, memory, backups, errors and checks",
            status,
        ),
        Endpoint::key(
            Method::GET,
            "/api/v1/server/settings",
            Target::Server,
            "How long things are kept and how long a sign-in lasts",
            read,
        ),
        Endpoint::key(
            Method::PATCH,
            "/api/v1/server/settings",
            Target::Server,
            "Change how long things are kept",
            change,
        ),
        Endpoint::raw::<need::Backup, _, _>(
            Method::GET,
            "/api/v1/server/backup",
            Target::Server,
            "Download the newest backup; Range continues a download",
            download,
        ),
        Endpoint::key(
            Method::POST,
            "/api/v1/server/backup",
            Target::Server,
            "Make a backup now, once an hour at most",
            make,
        ),
    ]
}

async fn status(
    call: Call,
    _: Pass<need::ServerSettings>,
    _: Nothing,
) -> Result<ServerStatus, Trouble> {
    let app = call.app.clone();
    let beat = Heartbeat::of(&app);
    tokio::task::spawn_blocking(move || {
        let now = app.clock.now();
        let kept = app
            .checked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let look = Look {
            data: &app.store.dir,
            config: &app.config,
            now,
            disk: &app.disk,
            beat: Some(beat),
            checked: kept
                .filter(|(at, _)| now - at < HOUR)
                .map(|(_, found)| found),
        };
        let facts = facts(&look)?;
        if look.checked.is_none() {
            let found = Some((now, facts.corrupt.clone()));
            *app.checked.lock().unwrap_or_else(PoisonError::into_inner) = found;
        }
        gather(&look, &facts)
    })
    .await
    .map_err(|error| Trouble::Internal(error.to_string()))?
}

async fn read(
    call: Call,
    _: Pass<need::ServerSettings>,
    _: Nothing,
) -> Result<ServerSettings, Trouble> {
    let config = call.app.config.clone();
    call.read(move |db, _, _| settings::read(db, &config)).await
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Asked {
    #[serde(default)]
    history: Option<i64>,
    #[serde(default)]
    audit: Option<i64>,
    #[serde(default)]
    session_idle: Option<i64>,
    #[serde(default)]
    session_max: Option<i64>,
    /// `false` turns off the reminder to copy backups away.
    #[serde(default)]
    remind: Option<bool>,
    /// Change nothing, only say what a shorter history would remove.
    #[serde(default)]
    dry_run: bool,
}

async fn change(
    call: Call,
    _: Pass<need::ServerSettings>,
    asked: Asked,
) -> Result<ServerSettings, Trouble> {
    call.session_only()?;
    let config = call.app.config.clone();
    let wanted = Change {
        history: asked.history,
        audit: asked.audit,
        session_idle: asked.session_idle,
        session_max: asked.session_max,
        remind: asked.remind,
    };
    if asked.dry_run {
        return call
            .read(move |db, access, _| {
                let mut found = settings::read(db, &config)?;
                settings::check(&wanted, &found)?;
                let days = wanted.history.unwrap_or(found.history.days);
                found.would_forget = Some(would_forget(db, access.now, days)?);
                Ok(found)
            })
            .await;
    }
    let confirmed = call.confirmed().is_ok();
    let ip = call.ip.to_string();
    let spot = call.spot.clone();
    let (changed, in_force) = call
        .write(move |tx, access, who| {
            spot.pass::<need::ServerSettings>(access, who)?;
            // Deleting what the team could still bring back, or making a session left open last for
            // years, takes more than that session.
            let is_grave = settings::forgets_sooner(tx.db, &config, &wanted)?
                || settings::lasts_longer(tx.db, &config, &wanted)?;
            if is_grave && !confirmed {
                return Err(Trouble::confirm("password"));
            }
            let changed = settings::change(tx, &config, &wanted, &who.account)?;
            audit::write(
                tx.db,
                tx.now,
                &audit::Entry {
                    actor: Some(&who.account),
                    credential: Some(&who.credential),
                    ip: Some(&ip),
                    act: "server.settings",
                    place: "server",
                    detail: json!({
                        "history": wanted.history,
                        "audit": wanted.audit,
                        "sessionIdle": wanted.session_idle,
                        "sessionMax": wanted.session_max,
                        "remind": wanted.remind,
                    }),
                    ..audit::Entry::default()
                },
            )?;
            Ok((changed, settings::in_force(tx.db, &config)?))
        })
        .await?;
    call.app.set_in_force(in_force);
    Ok(changed)
}

async fn note(call: &Call, act: &'static str) -> Result<(), Trouble> {
    let ip = call.ip.to_string();
    call.write(move |tx, _, who| {
        audit::write(
            tx.db,
            tx.now,
            &audit::Entry {
                actor: Some(&who.account),
                credential: Some(&who.credential),
                ip: Some(&ip),
                act,
                place: "server",
                ..audit::Entry::default()
            },
        )
    })
    .await
}

fn shelf(app: &App) -> Shelf {
    Shelf::new(app.config.backups_in(&app.store.dir), &app.server_id)
}

/// Once an hour: whoever holds a key must not be able to make the server copy gigabytes over and
/// over.
async fn make(call: Call, _: Pass<need::Backup>, _: Nothing) -> Result<BackupFile, Trouble> {
    let app = call.app.clone();
    let now = app.clock.now();
    let shelf = shelf(&app);
    if app.disk.is_full(&shelf.folder) || app.disk.is_full(&app.store.dir) {
        return Err(Trouble::conflict(
            "the server's disk is almost full, so no backup was made; free some space first",
        ));
    }
    let last = app.asked_backup.load(Ordering::Relaxed);
    let free_again = last + HOUR;
    let taken = now < free_again
        || app
            .asked_backup
            .compare_exchange(last, now, Ordering::Relaxed, Ordering::Relaxed)
            .is_err();
    if taken {
        return Err(Trouble::too_many(
            ((free_again - now).max(1000) / 1000) as u64,
        ));
    }
    let target = shelf.folder.join(shelf.name_at(now));
    let data = app.store.dir.clone();
    let made = tokio::task::spawn_blocking(move || backup::make(&data, &target, now))
        .await
        .map_err(|error| Trouble::Internal(error.to_string()));
    let made = match made.and_then(|made| made) {
        Ok(made) => made,
        Err(error) => {
            // A failed one may be tried again.
            app.asked_backup.store(last, Ordering::Relaxed);
            return Err(error);
        }
    };
    note(&call, "backup.make").await?;
    let name = made.path.file_name().unwrap_or_default().to_string_lossy();
    Ok(BackupFile {
        name: name.into_owned(),
        at: now,
        bytes: made.bytes as i64,
        sound: None,
    })
}

/// What `Range: bytes=N-` or `bytes=N-M` asks for, as the first byte and the one after the last.
/// Anything else is answered with the whole file. `None` when it starts past the end.
fn wanted_part(request: &Request, size: u64) -> Option<(u64, u64)> {
    let part = || {
        let value = request.headers().get(header::RANGE)?.to_str().ok()?;
        let (start, last) = value.strip_prefix("bytes=")?.split_once('-')?;
        let start: u64 = start.parse().ok()?;
        let end = match last {
            "" => u64::MAX,
            last => last.parse::<u64>().ok()?.saturating_add(1),
        };
        (start < end).then_some((start, end))
    };
    match part() {
        Some((start, _)) if start >= size => None,
        Some((start, end)) => Some((start, end.min(size))),
        None => Some((0, size)),
    }
}

/// Whether this key takes the file for the first time. A download that goes on is one act, however
/// many pieces it comes in, but one that starts in the middle must not go unseen.
fn is_first(app: &App, credential: &str, file: &str) -> bool {
    const MOST: usize = 1000;
    let mut seen = app.downloads.lock().unwrap_or_else(PoisonError::into_inner);
    if seen.len() >= MOST {
        seen.clear();
    }
    seen.insert((credential.to_owned(), file.to_owned()))
}

/// Only ever a backup already on disk, never one made for this call. `name` in the query asks for
/// a particular one, so a continued download cannot switch files halfway.
async fn download(
    call: Call,
    _: Pass<need::Backup>,
    request: Request,
) -> Result<Response, Trouble> {
    call.confirmed()?;
    let shelf = shelf(&call.app);
    let wanted = request
        .uri()
        .query()
        .and_then(|query| query.strip_prefix("name="));
    let one = match wanted {
        Some(name) => shelf.list().into_iter().find(|one| one.name == name),
        None => shelf.newest(call.app.clock.now()),
    }
    .ok_or_else(Trouble::not_found)?;
    let Some((start, end)) = wanted_part(&request, one.bytes) else {
        let size = format!("bytes */{}", one.bytes);
        let refused = (
            StatusCode::RANGE_NOT_SATISFIABLE,
            [(header::CONTENT_RANGE, size)],
        );
        return Ok(refused.into_response());
    };
    let mut file = tokio::fs::File::open(&one.path).await?;
    file.seek(SeekFrom::Start(start)).await?;
    let credential = call.badge.as_ref().map_or("", |badge| &badge.id);
    let first = is_first(&call.app, credential, &one.name);
    if first || start == 0 {
        note(&call, "backup.download").await?;
    }
    let app = call.app.clone();
    let left = end - start;
    let is_end = end == one.bytes;
    // It has left the server once the last byte is handed over, not when the download starts. Marked
    // with that byte: nothing asks the stream for more once the announced length is sent.
    let body = stream::try_unfold((file, left), move |(mut file, left)| {
        let app = app.clone();
        async move {
            if left == 0 {
                return Ok(None);
            }
            let mut piece = vec![0; PIECE.min(usize::try_from(left).unwrap_or(PIECE))];
            let read = file.read(&mut piece).await?;
            if read == 0 {
                return Err(std::io::Error::other("the backup file got shorter"));
            }
            piece.truncate(read);
            if is_end
                && left == read as u64
                && let Err(error) = record::mark_left(&app.store.dir, app.clock.now())
            {
                app.log.error(app.clock.now(), None, &error.to_string());
            }
            let piece = bytes::Bytes::from(piece);
            Ok(Some((piece, (file, left - read as u64))))
        }
    });
    let whole = start == 0 && end == one.bytes;
    let status = match whole {
        true => StatusCode::OK,
        false => StatusCode::PARTIAL_CONTENT,
    };
    let mut response = (status, Body::from_stream(body)).into_response();
    let headers = response.headers_mut();
    let mut set = |name: header::HeaderName, value: String| {
        if let Ok(value) = value.parse() {
            headers.insert(name, value);
        }
    };
    set(header::CONTENT_TYPE, "application/zip".into());
    set(header::CONTENT_LENGTH, left.to_string());
    set(header::ACCEPT_RANGES, "bytes".into());
    set(
        header::CONTENT_DISPOSITION,
        format!("attachment; filename=\"{}\"", one.name),
    );
    set(
        header::HeaderName::from_static("x-apivo-backup-at"),
        one.at.to_string(),
    );
    if !whole {
        let range = format!("bytes {start}-{}/{}", end.saturating_sub(1), one.bytes);
        set(header::CONTENT_RANGE, range);
    }
    Ok(response)
}
