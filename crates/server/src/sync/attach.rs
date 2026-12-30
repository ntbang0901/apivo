//! Attached files. The server only holds them: who may read a file is asked through the item using
//! it, never by hash.

use std::time::Duration;

use apivo_access::{On, Pass, need};
use axum::{
    body::Body,
    extract::Request,
    http::{Method, header},
    response::{IntoResponse, Response},
};
use futures_util::{StreamExt, stream};
use rusqlite::{OptionalExtension, params};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::space;
use crate::{
    account::login::Done,
    door::{Call, Endpoint, Target, drain, error::Trouble, json},
    random,
};

const PATH: &str = "/api/v1/workspaces/{ws}/blobs/{sha256}";
const SLOWEST_PIECE: Duration = Duration::from_secs(60);
const PIECE: usize = 64 * 1024;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        Endpoint::raw::<need::Edit, _, _>(
            Method::PUT,
            PATH,
            Target::Item,
            "Upload a file attached to the item in the item query",
            put,
        ),
        Endpoint::raw::<need::See, _, _>(
            Method::GET,
            PATH,
            Target::Inside,
            "Download a file; needs permission to read the item using it",
            get,
        ),
        Endpoint::raw::<need::See, _, _>(
            Method::HEAD,
            PATH,
            Target::Inside,
            "Check whether a file exists; needs permission to read the item using it",
            get,
        ),
    ]
}

fn wanted(call: &Call) -> Result<String, Trouble> {
    let hash = &call.spot.last;
    let fits = hash.len() == 64 && hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    if fits {
        return Ok(hash.clone());
    }
    Err(Trouble::invalid_field(
        "sha256",
        "the hash is a SHA-256 written as 64 lowercase hex characters",
    ))
}

/// Removes the unfinished file when an upload does not complete, including when the sender gives
/// up.
struct Draft(std::path::PathBuf);

impl Drop for Draft {
    fn drop(&mut self) {
        // Once renamed into place there is nothing left to remove.
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Always ask for the full content, even when the server already has it: saying "already here"
/// would disclose that.
async fn put(call: Call, _: Pass<need::Edit>, request: Request) -> Result<Response, Trouble> {
    let hash = wanted(&call)?;
    // Files can wait; what people typed cannot, so sync goes on.
    if call.app.disk.is_full(&call.app.store.dir) {
        drain(request.into_body(), call.app.config.limits.blob).await;
        return Err(Trouble::too_large(
            "the server's disk is almost full, so it takes no more files; tell the server's owner",
        ));
    }
    let limit = call.app.config.limits.blob;
    let too_large = || Trouble::too_large("the file is larger than the server allows");
    let declared = request
        .headers()
        .get(header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok()?.parse::<usize>().ok());
    if declared.is_some_and(|size| size > limit) {
        drain(request.into_body(), limit).await;
        return Err(too_large());
    }
    let draft = Draft(call.app.store.blobs.draft()?);
    let mut file = tokio::fs::File::create(&draft.0).await?;
    let mut pieces = request.into_body().into_data_stream();
    let (mut size, mut digest) = (0, Sha256::new());
    loop {
        let next = tokio::time::timeout(SLOWEST_PIECE, pieces.next())
            .await
            .map_err(|_| Trouble::invalid("the file was sent too slowly"))?;
        let Some(piece) = next else {
            break;
        };
        let piece = piece.map_err(|_| Trouble::invalid("could not read the file being sent"))?;
        size += piece.len();
        if size > limit {
            return Err(too_large());
        }
        digest.update(&piece);
        file.write_all(&piece).await?;
    }
    file.sync_all().await?;
    if random::hex(&digest.finalize()) != hash {
        return Err(Trouble::invalid_field(
            "sha256",
            "the content does not match the announced hash",
        ));
    }
    let spot = call.spot.clone();
    let blobs = call.app.store.blobs.clone();
    call.write(move |tx, access, who| {
        let pass = spot.pass::<need::Edit>(access, who)?;
        let (workspace, team) = space(&pass)?;
        let root = pass.path.root.as_ref().ok_or_else(Trouble::not_found)?;
        blobs.adopt(tx, &draft.0, &hash, size)?;
        tx.db.execute(
            "INSERT OR IGNORE INTO blob_use (hash, workspace, root, team, owner, at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![hash, workspace, root.0, team, who.account, tx.now],
        )?;
        Ok(())
    })
    .await?;
    Ok(json(&Done {}))
}

enum Held {
    Inline(Vec<u8>),
    File(std::fs::File),
}

async fn get(call: Call, _: Pass<need::See>, request: Request) -> Result<Response, Trouble> {
    let hash = wanted(&call)?;
    let workspace = call.spot.workspace.clone();
    let blobs = call.app.store.blobs.clone();
    let (held, size) = call
        .read(move |db, access, who| {
            access.enter(who, &workspace)?;
            let roots: Vec<String> = db
                .prepare("SELECT root FROM blob_use WHERE hash = ?1 AND workspace = ?2")?
                .query_map([&hash, &workspace], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            let readable = roots.iter().any(|root| {
                access
                    .check::<need::Read>(who, On::Item(&workspace, root))
                    .is_ok()
            });
            if !readable {
                return Err(Trouble::not_found());
            }
            let (size, data): (i64, Option<Vec<u8>>) = db
                .query_row(
                    "SELECT size, data FROM blob WHERE hash = ?1",
                    [&hash],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?
                .ok_or_else(Trouble::not_found)?;
            // Open it right here: while the row exists, so does the file.
            let held = match data {
                Some(data) => Held::Inline(data),
                None => Held::File(std::fs::File::open(blobs.path(&hash))?),
            };
            Ok((held, size))
        })
        .await?;
    let headers = [
        (header::CONTENT_TYPE, "application/octet-stream".to_owned()),
        (header::CONTENT_LENGTH, size.to_string()),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
    ];
    let body = match held {
        _ if request.method() == Method::HEAD => Body::empty(),
        Held::Inline(data) => Body::from(data),
        Held::File(file) => {
            let file = tokio::fs::File::from_std(file);
            Body::from_stream(stream::try_unfold(file, |mut file| async move {
                let mut piece = vec![0; PIECE];
                let read = file.read(&mut piece).await?;
                piece.truncate(read);
                Ok::<_, std::io::Error>((read > 0).then(|| (bytes::Bytes::from(piece), file)))
            }))
        }
    };
    Ok((headers, body).into_response())
}
