//! The methods of the chat panel.

use std::sync::Arc;

use apivo_acp::{Command, Modes, Setting, Usage};
use apivo_local::Chat;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

mod open;

use self::open::{code_folder, new_chat, start_with};
use super::{
    agents::{self, ChatAgent},
    entries::{ChatEntry, ChatItem, ChatNotice},
    live::{ChatQuestion, ChatQueued},
    prompt,
    starting::Place,
};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::agent::{TurnLimits, covering},
    route::{Nothing, Route},
    space::Space,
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
    /// How far the turn this message starts may go.
    limits: Option<TurnLimits>,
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
    chat.ok_or_else(|| ApiError::not_found("there is no such conversation"))
}

fn messages(
    ctx: &Ctx,
    chat: &str,
    after: i64,
    is_over: bool,
) -> Result<Vec<ChatMessage>, ApiError> {
    let lines = ctx.db().chat_lines(chat, after)?;
    Ok(lines
        .into_iter()
        .filter_map(|line| {
            let mut entry: ChatEntry = serde_json::from_str(&line.body).ok()?;
            if is_over {
                entry.close(false);
            }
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
    // One at a time: two would empty and fill the same folder at once.
    let order = ctx.app.chats().order.lock().await;
    agents::install(&ctx.app, &path).await?;
    drop(order);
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
                running: busy || hub.is_starting(&chat.id),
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
    let starting = hub.is_starting(&chat.id);
    let has_messages = ctx.db().chat_end(&chat.id)?.0 > 0;
    let dead_end = !chat.session.is_empty() && !chat.resumable && has_messages;
    let mut state = ChatState {
        starting,
        alive: live.is_some(),
        read_only: live.is_none() && !starting && dead_end,
        folder: Some(chat.folder.clone()).filter(|folder| !folder.is_empty()),
        queue: hub.waiting(&chat.id),
        ..ChatState::default()
    };
    // Whatever was under way when the app was killed is not any more.
    let is_over = live.is_none() && !starting;
    if let Some(live) = live {
        let seen = live.seen();
        state.running = seen.running;
        state.stopping_since = seen.stopping_since;
        state.queue.extend(seen.queue);
        state.questions = seen.questions;
        state.modes = seen.modes;
        state.settings = seen.settings;
        state.commands = seen.commands;
        state.usage = seen.usage;
    }
    Ok(ChatView {
        messages: messages(&ctx, &chat.id, params.after.unwrap_or(0), is_over)?,
        id: chat.id,
        agent: chat.agent,
        title: chat.title,
        state,
    })
}

async fn send(ctx: Ctx, params: ChatSendParams) -> Result<(), ApiError> {
    let chat = found(&ctx, &params.chat)?;
    let mut text = params.text;
    if params.replace_secrets == Some(true) {
        text = prompt::with_names(&text, &prompt::secrets(&ctx).await?);
    }
    if text.trim().is_empty() {
        return Err(ApiError::invalid("there is nothing to send"));
    }
    if let Some(limits) = &params.limits {
        limits.check().map_err(ApiError::invalid)?;
    }
    let door = covering(&ctx).await?;
    let title = prompt::title(&door.text(&text));
    let items = params.items.unwrap_or_default();
    let mut message = ChatQueued::new(text, items, params.limits);
    let hub = ctx.app.chats();
    let place = loop {
        if let Some(live) = hub.live(&chat.id) {
            ctx.db().touch_chat(&chat.id, &title)?;
            match live.send(message).await {
                Ok(()) => return Ok(()),
                Err(back) => message = back,
            }
        }
        match hub.wait_for_start(&chat.id, message) {
            Ok(()) => {
                ctx.db().touch_chat(&chat.id, &title)?;
                ctx.app.chat_changed(&chat.workspace, &chat.id);
                return Ok(());
            }
            Err(back) => message = back,
        }
        let place = Place::take(&ctx.app, &chat.workspace, &chat.id);
        // It may have been started between the two looks.
        if let Some(place) = place
            && hub.live(&chat.id).is_none()
        {
            break place;
        }
    };
    start_with(&ctx, &place, message, &title).await
}

async fn check(ctx: Ctx, params: ChatCheckParams) -> Result<Vec<String>, ApiError> {
    enabled(&ctx)?;
    Ok(prompt::named_in(
        &params.text,
        &prompt::secrets(&ctx).await?,
    ))
}

/// Returns the messages that were waiting, for the composer. Each is given back once.
async fn stop(ctx: Ctx, params: ChatStopParams) -> Result<Vec<ChatQueued>, ApiError> {
    let chat = found(&ctx, &params.chat)?;
    let hub = ctx.app.chats();
    let mut waiting = hub.take_unsent(&chat.id);
    waiting.extend(hub.call_off(&chat.id));
    if let Some(live) = hub.live(&chat.id) {
        waiting.extend(live.stop());
        if params.force == Some(true) {
            live.force();
        }
    }
    if !waiting.is_empty() {
        ctx.app.chat_changed(&chat.workspace, &chat.id);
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
    let hub = ctx.app.chats();
    hub.drop_waiting(&chat.id, params.id);
    if let Some(live) = hub.live(&chat.id) {
        live.unqueue(params.id);
    }
    ctx.app.chat_changed(&chat.workspace, &chat.id);
    Ok(())
}

async fn configure(ctx: Ctx, params: ChatConfigureParams) -> Result<(), ApiError> {
    let chat = found(&ctx, &params.chat)?;
    let live = ctx.app.chats().live(&chat.id);
    if let Some(folder) = params.folder {
        if live.as_ref().is_some_and(|live| live.is_running())
            || ctx.app.chats().is_starting(&chat.id)
        {
            return Err(ApiError::refused(
                "stop the agent before changing its folder",
            ));
        }
        ctx.db().set_chat_folder(&chat.id, &code_folder(folder)?)?;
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
    hub.take_unsent(&chat.id);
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
