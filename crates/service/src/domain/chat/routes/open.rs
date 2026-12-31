//! Starting an agent for a conversation, new or taken up again.

use std::{path::Path, sync::Arc};

use apivo_local::{Chat, ChatLine, now};

use super::{
    super::{
        AT_ONCE, agents,
        entries::{ChatEntry, ChatNotice, ChatStop, Transcript},
        live::{self, ChatQueued, Live},
        start::{self, Problem, Wanted},
        starting::Place,
    },
    ChatProblem, ChatStartParams, ChatStarted, enabled, found,
};
use crate::{ApiError, App, ctx::Ctx, domain::agent::covering};

fn is_full(app: &App) -> bool {
    app.chats().all().len() >= AT_ONCE
}

/// Refuses while every process allowed is working, before anything is recorded.
fn can_make_room(app: &App) -> Result<(), ApiError> {
    let all = app.chats().all();
    match is_full(app) && all.iter().all(|one| one.idle_since().is_none()) {
        true => Err(ApiError::refused(format!(
            "{AT_ONCE} agents are working; stop one first"
        ))),
        false => Ok(()),
    }
}

/// Ends the longest idle process when there is no room for one more.
fn make_room(app: &App) -> Result<(), ApiError> {
    can_make_room(app)?;
    let all = app.chats().all();
    // One whose conversation can be opened again goes first.
    let idle = all
        .iter()
        .filter_map(|one| Some(((!one.resumable, one.idle_since()?), one)))
        .min_by_key(|(key, _)| *key);
    if let Some((_, idle)) = idle.filter(|_| is_full(app)) {
        app.chats().forget(idle);
        idle.shut();
    }
    Ok(())
}

enum Begun {
    Live(Arc<Live>),
    /// Why not, with the transcript to say so in.
    Not(Problem, Transcript),
    /// The user stopped it, or left.
    CalledOff(Transcript),
}

/// The conversation a process is started for.
struct For<'a> {
    chat: &'a Chat,
    /// The session of an earlier process to go on with.
    session: Option<&'a str>,
    /// Turns it has had.
    turns: u32,
    /// Where a message already recorded is, whose turn opens as soon as the process is there.
    recorded: Option<usize>,
}

async fn begin(
    ctx: &Ctx,
    place: &Place,
    wanted: For<'_>,
    transcript: Transcript,
) -> Result<Begun, ApiError> {
    let For { chat, .. } = wanted;
    let space = ctx.space()?.clone();
    let known = agents::known(&chat.agent)?;
    let launch = async {
        let order = ctx.app.chats().order.lock().await;
        make_room(&ctx.app)
            .map_err(|error| Problem::new(ChatNotice::StartFailed, error.message))?;
        let asked = Wanted {
            known,
            workspace: (&space.id, &space.root),
            folder: Some(&*chat.folder).filter(|folder| !folder.is_empty()),
            session: wanted.session,
        };
        Ok((order, start::launch(&ctx.app, asked).await?))
    };
    let launched = tokio::select! {
        launched = launch => launched,
        () = place.starting.called_off() => return Ok(Begun::CalledOff(transcript)),
    };
    let (_order, started) = match launched {
        Ok(launched) => launched,
        Err(problem) => return Ok(Begun::Not(problem, transcript)),
    };
    let live = Live::new(
        &ctx.app,
        chat.id.clone(),
        chat.workspace.clone(),
        known,
        started.code,
        started.session.id.clone(),
        started.resumable,
        started.client,
        live::Start {
            transcript,
            modes: started.session.modes,
            settings: started.session.settings,
            commands: vec![],
            turns: wanted.turns,
            door: covering(ctx).await?,
        },
    );
    for heard in started.early {
        if let apivo_acp::Incoming::Update { update, .. } = heard {
            live.hear_update(update);
        }
    }
    if let Some(from) = wanted.recorded {
        live.open_recorded(from);
    }
    if !place.fill(&live) {
        return Ok(Begun::CalledOff(Transcript::open(&ctx.app, &chat.id)?));
    }
    ctx.db()
        .set_chat_session(&chat.id, &started.session.id, started.resumable)?;
    tokio::spawn(live::pump(live.clone(), started.incoming));
    live.publish();
    Ok(Begun::Live(live))
}

/// Starts the process of a conversation for a message, which is recorded first: it is never lost with a
/// process that does not come up.
pub(super) async fn start_with(
    ctx: &Ctx,
    place: &Place,
    message: ChatQueued,
    title: &str,
) -> Result<(), ApiError> {
    // Read once the place is taken, as the process before may have changed it.
    let chat = found(ctx, &place.chat)?;
    let earlier = ctx.db().chat_lines(&chat.id, 0)?;
    let session = earlier_session(&chat, &earlier).map_err(|_| {
        ApiError::refused("this agent cannot continue an earlier conversation; start a new one")
    })?;
    can_make_room(&ctx.app)?;
    let mut transcript = Transcript::open(&ctx.app, &chat.id)?;
    let recorded = transcript.push(ChatEntry::User {
        text: message.text.clone(),
        items: message.items.clone(),
        plan: vec![],
        limits: message.limits.clone(),
    });
    ctx.db().touch_chat(&chat.id, title)?;
    let door = covering(ctx).await?;
    transcript.flush(&ctx.app, &door);
    ctx.app.chat_changed(&chat.workspace, &chat.id);
    let wanted = For {
        chat: &chat,
        session,
        turns: turns_of(&earlier),
        recorded: Some(recorded),
    };
    let (mut transcript, stop) = match begin(ctx, place, wanted, transcript).await? {
        Begun::Live(live) => {
            live.begin(message, place.finish()).await;
            return Ok(());
        }
        Begun::Not(Problem { notice, detail }, mut transcript) => {
            if notice == ChatNotice::Gone {
                ctx.db().set_chat_session(&chat.id, &chat.session, false)?;
            }
            transcript.push(ChatEntry::Notice { notice, detail });
            (transcript, ChatStop::Failed)
        }
        Begun::CalledOff(transcript) => (transcript, ChatStop::Stopped),
    };
    transcript.push(ChatEntry::End {
        stop,
        turn: None,
        changed: 0,
    });
    transcript.flush(&ctx.app, &door);
    Ok(())
}

/// Empty for the app's own folder.
pub(super) fn code_folder(folder: String) -> Result<String, ApiError> {
    let path = Path::new(&folder);
    if !folder.is_empty() && (!path.is_absolute() || !path.is_dir()) {
        return Err(ApiError::invalid(format!("there is no folder {folder}")));
    }
    Ok(folder)
}

pub(super) async fn new_chat(ctx: Ctx, params: ChatStartParams) -> Result<ChatStarted, ApiError> {
    if let Some(chat) = params.chat {
        return restart(&ctx, &chat).await;
    }
    let space = enabled(&ctx)?.clone();
    let chat = Chat {
        id: apivo_store::new_id(),
        workspace: space.id.clone(),
        agent: agents::known(&params.agent)?.id.into(),
        title: String::new(),
        session: String::new(),
        resumable: false,
        folder: code_folder(params.folder.unwrap_or_default())?,
        updated_at: now(),
    };
    can_make_room(&ctx.app)?;
    let place = Place::take(&ctx.app, &space.id, &chat.id).ok_or_else(ApiError::broken)?;
    ctx.db().add_chat(&chat)?;
    let wanted = For {
        chat: &chat,
        session: None,
        turns: 0,
        recorded: None,
    };
    started(&ctx, &place, wanted).await
}

/// Starts a process with nothing to say to it yet.
async fn started(ctx: &Ctx, place: &Place, wanted: For<'_>) -> Result<ChatStarted, ApiError> {
    let id = wanted.chat.id.clone();
    let transcript = Transcript::open(&ctx.app, &id)?;
    match begin(ctx, place, wanted, transcript).await? {
        Begun::Live(live) => {
            live.take_later(place.finish()).await;
            Ok(ChatStarted {
                id: Some(id),
                problem: None,
            })
        }
        Begun::Not(problem, _) => not_started(ctx, problem).await,
        // Whoever called it off knows.
        Begun::CalledOff(_) => Ok(ChatStarted {
            id: None,
            problem: None,
        }),
    }
}

async fn not_started(ctx: &Ctx, problem: Problem) -> Result<ChatStarted, ApiError> {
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
fn turns_of(lines: &[ChatLine]) -> u32 {
    let turns = lines
        .iter()
        .filter_map(|line| serde_json::from_str::<ChatEntry>(&line.body).ok())
        .filter(|entry| matches!(entry, ChatEntry::User { .. }))
        .count();
    u32::try_from(turns).unwrap_or(u32::MAX)
}

/// The session to open again. A conversation with no message yet has none worth it.
fn earlier_session<'a>(chat: &'a Chat, lines: &[ChatLine]) -> Result<Option<&'a str>, Problem> {
    if lines.is_empty() || chat.session.is_empty() {
        return Ok(None);
    }
    match chat.resumable {
        true => Ok(Some(&chat.session)),
        false => Err(Problem::new(ChatNotice::Gone, "")),
    }
}

/// Starts the process of an earlier conversation without saying anything to it.
async fn restart(ctx: &Ctx, id: &str) -> Result<ChatStarted, ApiError> {
    let chat = found(ctx, id)?;
    let hub = ctx.app.chats();
    let is_there = || ChatStarted {
        id: Some(id.into()),
        problem: None,
    };
    if hub.live(id).is_some() {
        return Ok(is_there());
    }
    let place = Place::take(&ctx.app, &chat.workspace, id);
    let Some(place) = place.filter(|_| hub.live(id).is_none()) else {
        return Ok(is_there());
    };
    let chat = found(ctx, id)?;
    let lines = ctx.db().chat_lines(id, 0)?;
    let session = match earlier_session(&chat, &lines) {
        Ok(session) => session,
        Err(problem) => return not_started(ctx, problem).await,
    };
    can_make_room(&ctx.app)?;
    let wanted = For {
        chat: &chat,
        session,
        turns: turns_of(&lines),
        recorded: None,
    };
    started(ctx, &place, wanted).await
}
