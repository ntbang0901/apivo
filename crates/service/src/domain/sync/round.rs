//! One sync round: ask the sync machine, send calls, feed answers back, until in step or stopped.

use std::sync::Arc;

use apivo_git::Git;
use apivo_local::{LogRow, now};
use apivo_remote::RemoteError;
use apivo_sync::{ChangeKind, Disk, Heard, Report, Step, Why};

use super::{
    session::{Session, not_connected},
    state::{Removal, StopReason},
};
use crate::{ApiError, App, domain::remote::connect, space::Space};

/// A round longer than this is spinning.
const MOST_CALLS: usize = 2000;
const MOST_PAGE: u32 = apivo_wire::MAX_OPS as u32;
const LEAST_PAGE: u32 = 50;

#[derive(Debug, PartialEq)]
pub(crate) enum Outcome {
    Done,
    Offline,
    Stopped,
}

pub(crate) async fn run(
    app: &App,
    space: &Arc<Space>,
    session: &Arc<Session>,
) -> Result<Outcome, ApiError> {
    let _one = session.round.lock().await;
    let done = calls(app, space, session).await;
    // A full disk or unwritable file must show, not only sit in one command's answer.
    if let Err(error) = &done {
        session.set_status(|status| {
            if !status.signed_out {
                status.stopped = Some(StopReason::Failed);
                status.message = Some(error.message.clone());
            }
        });
    }
    done
}

async fn calls(app: &App, space: &Arc<Space>, session: &Arc<Session>) -> Result<Outcome, ApiError> {
    let link = app.db().sync_link(&session.workspace)?;
    let link = link.ok_or_else(not_connected)?;
    let (remote, _) = match connect(app, &link.remote) {
        Ok(found) => found,
        Err(error) => {
            session.set_status(|status| status.signed_out = true);
            return Err(error);
        }
    };
    let mut interrupted = 0;
    for _ in 0..MOST_CALLS {
        if session.is_closed() {
            return Err(not_connected());
        }
        // If not open, open while holding the file lock, since opening may have to reclaim
        // half-written files.
        let step = match session.with_open(|engine| engine.next_step()) {
            Some(step) => step,
            None => {
                session
                    .with_engine(app, space, |engine, _| Ok(engine.next_step()))
                    .await?
            }
        };
        match step {
            Step::Call(call) => {
                let answer = remote.call(&link.remote_workspace, call).await;
                let (heard, ended) = match answer {
                    Ok(heard) => (heard, None),
                    Err(RemoteError::Offline(message) | RemoteError::Later(message)) => {
                        (Heard::Lost, Some((Outcome::Offline, message, false)))
                    }
                    Err(error @ RemoteError::NoKey(_)) => (
                        Heard::NoKey,
                        Some((Outcome::Stopped, error.to_string(), true)),
                    ),
                    Err(error) => (
                        Heard::Lost,
                        Some((Outcome::Stopped, error.to_string(), false)),
                    ),
                };
                let heard = session
                    .with_engine(app, space, move |engine, disk| engine.hear(disk, heard))
                    .await;
                if let Some((outcome, message, signed_out)) = ended {
                    // May only be a slow line not finishing a full page.
                    session.with_open(|engine| engine.page = (engine.page / 2).max(LEAST_PAGE));
                    session.set_status(|status| {
                        status.offline = outcome == Outcome::Offline;
                        status.signed_out = signed_out;
                        status.stopped = (outcome == Outcome::Stopped && !signed_out)
                            .then_some(StopReason::Failed);
                        status.message = Some(message);
                    });
                    return Ok(outcome);
                }
                session.set_status(|status| status.offline = false);
                // The file was edited while writing: snapshot again and do another round.
                if let Err(error) = heard {
                    interrupted += 1;
                    if interrupted > 3 {
                        return Err(error);
                    }
                }
            }
            Step::Done(report) => {
                log(app, session, &report)?;
                session.with_open(|engine| engine.page = MOST_PAGE);
                let branch = Git::branch_of(&space.root);
                app.db().synced(&session.workspace, branch.as_deref())?;
                session.set_status(|status| {
                    status.offline = false;
                    status.signed_out = false;
                    status.stopped = None;
                    status.message = None;
                    status.removals.clear();
                });
                return Ok(Outcome::Done);
            }
            Step::Stop(why) => {
                stopped(app, space, session, why).await?;
                return Ok(Outcome::Stopped);
            }
        }
    }
    Err(ApiError::refused(
        "syncing did not settle; the app will try again later",
    ))
}

async fn stopped(
    app: &App,
    space: &Arc<Space>,
    session: &Arc<Session>,
    why: Why,
) -> Result<(), ApiError> {
    match why {
        Why::NoKey => session.set_status(|status| status.signed_out = true),
        Why::Gone => session.set_status(|status| {
            status.stopped = Some(StopReason::Gone);
            status.message = None;
        }),
        Why::Removals(ids) => {
            let removals = session
                .with_engine(app, space, move |engine, disk| {
                    let _ = disk.snapshot()?;
                    let mut gone: Vec<Removal> = ids
                        .iter()
                        .filter_map(|id| {
                            let base = engine.state().base.get(id)?;
                            let name = base.content.get("name").and_then(serde_json::Value::as_str);
                            Some(Removal {
                                id: id.clone(),
                                kind: base.kind.clone(),
                                name: name.unwrap_or_default().to_owned(),
                            })
                        })
                        .collect();
                    // Containers come first, since losing them loses the most.
                    let rank = |kind: &str| match kind {
                        "collection" => 0,
                        "folder" => 1,
                        _ => 2,
                    };
                    gone.sort_by(|a, b| (rank(&a.kind), &a.name).cmp(&(rank(&b.kind), &b.name)));
                    Ok(gone)
                })
                .await?;
            session.set_status(|status| {
                status.stopped = Some(StopReason::Removals);
                status.removals = removals;
                status.message = None;
            });
        }
    }
    Ok(())
}

fn log(app: &App, session: &Session, report: &Report) -> Result<(), ApiError> {
    let row = |what: &str, item: &str, kind: &str, name: &str, by: &str| LogRow {
        id: 0,
        at: now(),
        what: what.into(),
        item: item.into(),
        kind: kind.into(),
        name: name.into(),
        by: by.into(),
    };
    let mut rows: Vec<LogRow> = (report.changes.iter())
        .map(|change| {
            let what = match change.what {
                ChangeKind::Added => "added",
                ChangeKind::Updated => "updated",
                ChangeKind::Moved => "moved",
                ChangeKind::Removed => "removed",
                ChangeKind::Unseen => "unseen",
                ChangeKind::Restored => "restored",
            };
            row(what, &change.id, &change.kind, &change.name, &change.by)
        })
        .collect();
    if report.sent > 0 {
        rows.push(row("sent", "", "", &report.sent.to_string(), ""));
    }
    for (what, count) in [
        ("revived", report.notes.revived),
        ("placeLost", report.notes.place_lost),
    ] {
        if count > 0 {
            rows.push(row(what, "", "", &count.to_string(), ""));
        }
    }
    if !rows.is_empty() {
        app.db().add_sync_log(&session.workspace, &rows)?;
    }
    Ok(())
}
