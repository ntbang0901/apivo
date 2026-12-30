//! Starting an agent for a conversation, new or taken up again.

use std::{path::Path, sync::Arc};

use apivo_local::{Chat, ChatLine, now};

use super::{
    super::{
        AT_ONCE,
        agents::{self, Known},
        entries::{ChatEntry, ChatNotice, Transcript},
        live::{self, Live},
        start::{self, Problem, Started, Wanted},
    },
    ChatProblem, ChatStartParams, ChatStarted, enabled, found,
};
use crate::{
    ApiError, App,
    ctx::Ctx,
    domain::agent::covering,
    space::{Space, lock},
};

/// Ends the longest idle process when there is no room for one more.
pub(super) fn make_room(app: &App) -> Result<(), ApiError> {
    let hub = app.chats();
    let live = hub.all();
    if live.len() < AT_ONCE {
        return Ok(());
    }
    // One whose conversation can be opened again goes first.
    let idle = live
        .iter()
        .filter_map(|one| Some(((!one.resumable, one.idle_since()?), one)))
        .min_by_key(|(key, _)| *key);
    let Some((_, idle)) = idle else {
        return Err(ApiError::refused(format!(
            "{AT_ONCE} agents are working; stop one first"
        )));
    };
    hub.forget(idle);
    idle.shut();
    Ok(())
}

/// Puts a started process to work on a conversation.
pub(super) async fn run(
    ctx: &Ctx,
    chat: &mut Chat,
    known: &'static Known,
    started: Started,
    transcript: Transcript,
    turns: u32,
) -> Result<Arc<Live>, ApiError> {
    chat.session.clone_from(&started.session.id);
    chat.resumable = started.resumable;
    ctx.db().save_chat(chat)?;
    let live = Live::new(
        &ctx.app,
        chat.id.clone(),
        chat.workspace.clone(),
        known,
        started.code,
        started.session.id,
        started.resumable,
        started.client,
        live::Start {
            transcript,
            modes: started.session.modes,
            settings: started.session.settings,
            commands: vec![],
            turns,
            door: covering(ctx).await?,
        },
    );
    for heard in started.early {
        if let apivo_acp::Incoming::Update { update, .. } = heard {
            live.hear_update(update);
        }
    }
    lock(&ctx.app.chats().live).insert(chat.id.clone(), live.clone());
    tokio::spawn(live::pump(live.clone(), started.incoming));
    live.publish();
    Ok(live)
}

pub(super) fn wanted<'a>(
    known: &'static Known,
    space: &'a Space,
    folder: Option<&'a str>,
    session: Option<&'a str>,
) -> Wanted<'a> {
    Wanted {
        known,
        workspace: (&space.id, &space.root),
        folder,
        session,
    }
}

/// Empty for the app's own folder.
pub(super) fn code_folder(folder: String) -> Result<String, ApiError> {
    let path = Path::new(&folder);
    if !folder.is_empty() && (!path.is_absolute() || !path.is_dir()) {
        return Err(ApiError::invalid(format!("there is no folder {folder}")));
    }
    Ok(folder)
}

pub(super) fn chosen(folder: &str) -> Option<&str> {
    Some(folder).filter(|folder| !folder.is_empty())
}

pub(super) async fn new_chat(ctx: Ctx, params: ChatStartParams) -> Result<ChatStarted, ApiError> {
    if let Some(chat) = params.chat {
        return restart(&ctx, &chat).await;
    }
    let space = enabled(&ctx)?.clone();
    let known = agents::known(&params.agent)?;
    let folder = code_folder(params.folder.unwrap_or_default())?;
    let mut chat = Chat {
        id: apivo_store::new_id(),
        workspace: space.id.clone(),
        agent: known.id.into(),
        title: String::new(),
        session: String::new(),
        resumable: false,
        folder,
        updated_at: now(),
    };
    let hub = ctx.app.chats();
    let _order = hub.order.lock().await;
    make_room(&ctx.app)?;
    let asked = wanted(known, &space, chosen(&chat.folder), None);
    match start::launch(&ctx.app, asked).await {
        Ok(started) => {
            let transcript = Transcript::open(&ctx.app, &chat.id)?;
            run(&ctx, &mut chat, known, started, transcript, 0).await?;
            Ok(ChatStarted {
                id: Some(chat.id),
                problem: None,
            })
        }
        Err(problem) => not_started(&ctx, problem).await,
    }
}

pub(super) async fn not_started(ctx: &Ctx, problem: Problem) -> Result<ChatStarted, ApiError> {
    let door = covering(ctx).await?;
    let detail = problem.detail.iter().map(|line| door.server(line));
    Ok(ChatStarted {
        id: None,
        problem: Some(ChatProblem {
            notice: problem.notice,
            detail: detail.collect(),
        }),
    })
}

/// How many messages the user has sent, which numbers the turns.
pub(super) fn turns_of(lines: &[ChatLine]) -> u32 {
    let turns = lines
        .iter()
        .filter_map(|line| serde_json::from_str::<ChatEntry>(&line.body).ok())
        .filter(|entry| matches!(entry, ChatEntry::User { .. }))
        .count();
    u32::try_from(turns).unwrap_or(u32::MAX)
}

/// The session to open again. A conversation with no message yet has none worth it.
pub(super) fn earlier_session<'a>(
    chat: &'a Chat,
    lines: &[ChatLine],
) -> Result<Option<&'a str>, Problem> {
    if lines.is_empty() || chat.session.is_empty() {
        return Ok(None);
    }
    match chat.resumable {
        true => Ok(Some(&chat.session)),
        false => Err(Problem::new(ChatNotice::Gone, "")),
    }
}

/// Starts the process of an earlier conversation without saying anything to it.
pub(super) async fn restart(ctx: &Ctx, id: &str) -> Result<ChatStarted, ApiError> {
    let mut chat = found(ctx, id)?;
    let space = ctx.space()?.clone();
    let known = agents::known(&chat.agent)?;
    let hub = ctx.app.chats();
    let started = |chat: Chat| ChatStarted {
        id: Some(chat.id),
        problem: None,
    };
    let _order = hub.order.lock().await;
    if hub.live(&chat.id).is_some() {
        return Ok(started(chat));
    }
    let lines = ctx.db().chat_lines(&chat.id, 0)?;
    let folder = chat.folder.clone();
    let launched = match earlier_session(&chat, &lines) {
        Ok(session) => {
            make_room(&ctx.app)?;
            start::launch(&ctx.app, wanted(known, &space, chosen(&folder), session)).await
        }
        Err(problem) => Err(problem),
    };
    match launched {
        Ok(opened) => {
            let transcript = Transcript::open(&ctx.app, &chat.id)?;
            run(ctx, &mut chat, known, opened, transcript, turns_of(&lines)).await?;
            Ok(started(chat))
        }
        Err(problem) => not_started(ctx, problem).await,
    }
}
