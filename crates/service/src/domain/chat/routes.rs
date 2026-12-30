//! The methods of the chat panel.

use std::{path::Path, sync::Arc};

use apivo_acp::{Command, Modes, Setting, Usage};
use apivo_local::{Chat, ChatLine, now};
use serde::{Deserialize, Serialize};
use tokio::sync::Notify;
use ts_rs::TS;

use super::{
    AT_ONCE,
    agents::{self, ChatAgent, Known},
    entries::{ChatEntry, ChatItem, ChatNotice, ChatStop, Transcript},
    live::{self, ChatQuestion, ChatQueued, Live},
    prompt,
    start::{self, Problem, Started, Wanted},
};
use crate::{
    ApiError, App,
    ctx::Ctx,
    domain::agent::covering,
    route::{Nothing, Route},
    space::{Space, lock},
};

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("chat.agents", agents_here),
        Route::new("chat.install", install),
        Route::new("chat.list", list),
        Route::new("chat.read", read),
        Route::new("chat.start", new_chat),
        Route::new("chat.send", send),
        Route::new("chat.check", check),
        Route::new("chat.stop", stop),
        Route::new("chat.answer", answer),
        Route::new("chat.unqueue", unqueue),
        Route::new("chat.configure", configure),
        Route::new("chat.rename", rename),
        Route::new("chat.remove", remove),
        Route::new("chat.restore", restore),
    ]
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct ChatAgentsParams {
    /// Ask the terminal for its `PATH` again, after installing something.
    refresh: Option<bool>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct ChatSummary {
    id: String,
    agent: String,
    title: String,
    #[ts(type = "number")]
    updated_at: i64,
    running: bool,
}

#[derive(Serialize, TS)]
struct ChatMessage {
    #[ts(type = "number")]
    seq: i64,
    #[ts(type = "number")]
    rev: i64,
    entry: ChatEntry,
}

#[derive(Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct ChatState {
    running: bool,
    /// The process is being started for a message.
    starting: bool,
    #[ts(type = "number | null")]
    stopping_since: Option<i64>,
    queue: Vec<ChatQueued>,
    questions: Vec<ChatQuestion>,
    modes: Option<Modes>,
    settings: Vec<Setting>,
    commands: Vec<Command>,
    usage: Option<Usage>,
    /// The process is running.
    alive: bool,
    /// The agent cannot open this conversation again.
    read_only: bool,
    /// The code folder the agent works in.
    folder: Option<String>,
}

#[derive(Serialize, TS)]
struct ChatView {
    id: String,
    agent: String,
    title: String,
    messages: Vec<ChatMessage>,
    state: ChatState,
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct ChatReadParams {
    chat: String,
    /// Only messages changed after this revision.
    #[ts(optional, type = "number")]
    after: Option<i64>,
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct ChatStartParams {
    agent: String,
    folder: Option<String>,
    /// Start the process of this conversation again instead of a new one.
    chat: Option<String>,
}

#[derive(Serialize, TS)]
struct ChatProblem {
    notice: ChatNotice,
    detail: Vec<String>,
}

#[derive(Serialize, TS)]
struct ChatStarted {
    /// The new conversation, unless the agent could not be started.
    id: Option<String>,
    problem: Option<ChatProblem>,
}

#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(optional_fields)]
struct ChatSendParams {
    chat: String,
    text: String,
    items: Option<Vec<ChatItem>>,
    /// Write secret values found in the text as their variable names.
    replace_secrets: Option<bool>,
}

#[derive(Deserialize, TS)]
struct ChatCheckParams {
    text: String,
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct ChatStopParams {
    chat: String,
    /// End the process of an agent that does not stop.
    force: Option<bool>,
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct ChatAnswerParams {
    chat: String,
    question: u32,
    /// Absent to cancel.
    option: Option<String>,
}

#[derive(Deserialize, TS)]
struct ChatUnqueueParams {
    chat: String,
    id: u32,
}

#[derive(Deserialize, TS)]
struct ChatSettingValue {
    id: String,
    value: String,
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct ChatConfigureParams {
    chat: String,
    mode: Option<String>,
    setting: Option<ChatSettingValue>,
    /// Empty for the agent's own folder.
    folder: Option<String>,
}

#[derive(Deserialize, TS)]
struct ChatIdParams {
    chat: String,
}

#[derive(Deserialize, TS)]
struct ChatRenameParams {
    chat: String,
    title: String,
}

#[derive(Deserialize, TS)]
struct ChatInstallParams {
    agent: String,
}

fn enabled(ctx: &Ctx) -> Result<&Arc<Space>, ApiError> {
    if !ctx.app.settings().agents.enabled {
        return Err(ApiError::refused("AI agents are turned off in Settings"));
    }
    ctx.space()
}

fn found(ctx: &Ctx, chat: &str) -> Result<Chat, ApiError> {
    let space = enabled(ctx)?;
    let chat = ctx.db().chat(&space.id, chat)?;
    chat.ok_or_else(|| ApiError::invalid("there is no such conversation"))
}

fn messages(ctx: &Ctx, chat: &str, after: i64) -> Result<Vec<ChatMessage>, ApiError> {
    let lines = ctx.db().chat_lines(chat, after)?;
    Ok(lines
        .into_iter()
        .filter_map(|line| {
            let entry = serde_json::from_str(&line.body).ok()?;
            Some(ChatMessage {
                seq: line.seq,
                rev: line.rev,
                entry,
            })
        })
        .collect())
}

async fn agents_here(ctx: Ctx, params: ChatAgentsParams) -> Result<Vec<ChatAgent>, ApiError> {
    let path = ctx.app.agent_path(params.refresh == Some(true)).await;
    Ok(agents::detect(&ctx.app, &path).await)
}

async fn install(ctx: Ctx, params: ChatInstallParams) -> Result<Vec<ChatAgent>, ApiError> {
    enabled(&ctx)?;
    if params.agent != "codex" {
        return Err(ApiError::invalid("only Codex needs a bridge"));
    }
    let path = ctx.app.agent_path(true).await;
    agents::install(&ctx.app, &path).await?;
    Ok(agents::detect(&ctx.app, &path).await)
}

async fn list(ctx: Ctx, _: Nothing) -> Result<Vec<ChatSummary>, ApiError> {
    let space = enabled(&ctx)?;
    let hub = ctx.app.chats();
    let chats = ctx.db().chats(&space.id)?;
    Ok(chats
        .into_iter()
        .map(|chat| {
            let busy = hub.live(&chat.id).is_some_and(|live| live.is_running());
            ChatSummary {
                running: busy || lock(&hub.starting).contains_key(&chat.id),
                id: chat.id,
                agent: chat.agent,
                title: chat.title,
                updated_at: chat.updated_at,
            }
        })
        .collect())
}

async fn read(ctx: Ctx, params: ChatReadParams) -> Result<ChatView, ApiError> {
    let chat = found(&ctx, &params.chat)?;
    let hub = ctx.app.chats();
    let live = hub.live(&chat.id);
    let starting = lock(&hub.starting).contains_key(&chat.id);
    let has_messages = ctx.db().chat_end(&chat.id)?.0 > 0;
    let dead_end = !chat.session.is_empty() && !chat.resumable && has_messages;
    let mut state = ChatState {
        starting,
        alive: live.is_some(),
        read_only: live.is_none() && !starting && dead_end,
        folder: Some(chat.folder.clone()).filter(|folder| !folder.is_empty()),
        ..ChatState::default()
    };
    if let Some(live) = live {
        let seen = live.seen();
        state.running = seen.running;
        state.stopping_since = seen.stopping_since;
        state.queue = seen.queue;
        state.questions = seen.questions;
        state.modes = seen.modes;
        state.settings = seen.settings;
        state.commands = seen.commands;
        state.usage = seen.usage;
    }
    Ok(ChatView {
        messages: messages(&ctx, &chat.id, params.after.unwrap_or(0))?,
        id: chat.id,
        agent: chat.agent,
        title: chat.title,
        state,
    })
}

/// Ends the longest idle process when there is no room for one more.
fn make_room(app: &App) -> Result<(), ApiError> {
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
async fn run(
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

fn wanted<'a>(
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
fn code_folder(folder: String) -> Result<String, ApiError> {
    let path = Path::new(&folder);
    if !folder.is_empty() && (!path.is_absolute() || !path.is_dir()) {
        return Err(ApiError::invalid(format!("there is no folder {folder}")));
    }
    Ok(folder)
}

fn chosen(folder: &str) -> Option<&str> {
    Some(folder).filter(|folder| !folder.is_empty())
}

async fn new_chat(ctx: Ctx, params: ChatStartParams) -> Result<ChatStarted, ApiError> {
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

async fn send(ctx: Ctx, params: ChatSendParams) -> Result<(), ApiError> {
    let mut chat = found(&ctx, &params.chat)?;
    let space = ctx.space()?.clone();
    let mut text = params.text;
    if params.replace_secrets == Some(true) {
        text = prompt::with_names(&text, &prompt::secrets(&ctx).await?);
    }
    let items = params.items.unwrap_or_default();
    if text.trim().is_empty() {
        return Err(ApiError::invalid("there is nothing to send"));
    }
    let hub = ctx.app.chats();
    let door = covering(&ctx).await?;
    chat.updated_at = now();
    if chat.title.is_empty() {
        chat.title = prompt::title(&door.text(&text));
    }
    if let Some(live) = hub.live(&chat.id) {
        ctx.db().save_chat(&chat)?;
        live.send(text, items).await;
        return Ok(());
    }
    let _order = hub.order.lock().await;
    // Another window may have started it meanwhile.
    if let Some(live) = hub.live(&chat.id) {
        live.send(text, items).await;
        return Ok(());
    }
    let known = agents::known(&chat.agent)?;
    let earlier = ctx.db().chat_lines(&chat.id, 0)?;
    if earlier_session(&chat, &earlier).is_err() {
        return Err(ApiError::refused(
            "this agent cannot continue an earlier conversation; start a new one",
        ));
    }
    let turns = turns_of(&earlier);
    make_room(&ctx.app)?;
    // Recorded before the process starts, so the message is never lost with it.
    let mut transcript = Transcript::open(&ctx.app, &chat.id)?;
    let from = transcript.push(ChatEntry::User {
        text: text.clone(),
        items: items.clone(),
        plan: vec![],
    });
    ctx.db().save_chat(&chat)?;
    transcript.flush(&ctx.app, &door);
    let cancel = Arc::new(Notify::new());
    lock(&hub.starting).insert(chat.id.clone(), cancel.clone());
    ctx.app.chat_changed(&space.id, &chat.id);
    let session = earlier_session(&chat, &earlier).ok().flatten();
    let asked = wanted(known, &space, chosen(&chat.folder), session);
    let launched = tokio::select! {
        launched = start::launch(&ctx.app, asked) => Some(launched),
        () = cancel.notified() => None,
    };
    lock(&hub.starting).remove(&chat.id);
    match launched {
        Some(Ok(started)) => {
            let live = run(&ctx, &mut chat, known, started, transcript, turns).await?;
            live.begin(from, text, items).await;
            return Ok(());
        }
        Some(Err(Problem { notice, detail })) => {
            if notice == ChatNotice::Gone {
                chat.resumable = false;
                ctx.db().save_chat(&chat)?;
            }
            transcript.push(ChatEntry::Notice { notice, detail });
            transcript.push(ChatEntry::End {
                stop: ChatStop::Failed,
                turn: None,
                changed: 0,
            });
        }
        None => {
            transcript.push(ChatEntry::End {
                stop: ChatStop::Stopped,
                turn: None,
                changed: 0,
            });
        }
    }
    transcript.flush(&ctx.app, &door);
    ctx.app.chat_changed(&space.id, &chat.id);
    Ok(())
}

async fn check(ctx: Ctx, params: ChatCheckParams) -> Result<Vec<String>, ApiError> {
    enabled(&ctx)?;
    Ok(prompt::named_in(
        &params.text,
        &prompt::secrets(&ctx).await?,
    ))
}

/// Returns the messages that were waiting, for the composer.
async fn stop(ctx: Ctx, params: ChatStopParams) -> Result<Vec<String>, ApiError> {
    let chat = found(&ctx, &params.chat)?;
    let hub = ctx.app.chats();
    if hub.call_off(&chat.id) {
        return Ok(vec![]);
    }
    let Some(live) = hub.live(&chat.id) else {
        return Ok(vec![]);
    };
    let waiting = live.stop();
    if params.force == Some(true) {
        live.force();
    }
    Ok(waiting)
}

async fn answer(ctx: Ctx, params: ChatAnswerParams) -> Result<(), ApiError> {
    let chat = found(&ctx, &params.chat)?;
    if let Some(live) = ctx.app.chats().live(&chat.id) {
        live.answer(params.question, params.option.as_deref());
    }
    Ok(())
}

async fn unqueue(ctx: Ctx, params: ChatUnqueueParams) -> Result<(), ApiError> {
    let chat = found(&ctx, &params.chat)?;
    if let Some(live) = ctx.app.chats().live(&chat.id) {
        live.unqueue(params.id);
    }
    Ok(())
}

async fn configure(ctx: Ctx, params: ChatConfigureParams) -> Result<(), ApiError> {
    let mut chat = found(&ctx, &params.chat)?;
    let live = ctx.app.chats().live(&chat.id);
    if let Some(folder) = params.folder {
        if live.as_ref().is_some_and(|live| live.is_running()) {
            return Err(ApiError::refused(
                "stop the agent before changing its folder",
            ));
        }
        chat.folder = code_folder(folder)?;
        ctx.db().save_chat(&chat)?;
        // The next message starts it again, in the new folder.
        if let Some(live) = &live {
            ctx.app.chats().forget(live);
            live.shut();
        }
        ctx.app.chat_changed(&chat.workspace, &chat.id);
        return Ok(());
    }
    let live = live.ok_or_else(|| ApiError::refused("the agent is not running"))?;
    if let Some(mode) = params.mode {
        live.set_mode(&mode);
    }
    if let Some(setting) = params.setting {
        live.set_setting(&setting.id, &setting.value);
    }
    Ok(())
}

async fn rename(ctx: Ctx, params: ChatRenameParams) -> Result<(), ApiError> {
    let chat = found(&ctx, &params.chat)?;
    let door = covering(&ctx).await?;
    let title = door.text(params.title.trim());
    if title.is_empty() {
        return Err(ApiError::invalid("a conversation needs a name"));
    }
    ctx.db().rename_chat(&chat.workspace, &chat.id, &title)?;
    ctx.app.chat_changed(&chat.workspace, &chat.id);
    Ok(())
}

async fn remove(ctx: Ctx, params: ChatIdParams) -> Result<(), ApiError> {
    let chat = found(&ctx, &params.chat)?;
    let hub = ctx.app.chats();
    hub.call_off(&chat.id);
    if let Some(live) = hub.take(&chat.id) {
        live.shut();
    }
    ctx.db().set_chat_removed(&chat.workspace, &chat.id, true)?;
    ctx.app.chat_changed(&chat.workspace, &chat.id);
    Ok(())
}

async fn restore(ctx: Ctx, params: ChatIdParams) -> Result<(), ApiError> {
    let space = enabled(&ctx)?;
    ctx.db().set_chat_removed(&space.id, &params.chat, false)?;
    ctx.app.chat_changed(&space.id, &params.chat);
    Ok(())
}
