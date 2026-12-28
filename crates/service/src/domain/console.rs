//! Console: everything scripts print, every exchange on the network, every engine note.

use std::{collections::VecDeque, path::PathBuf, sync::Mutex};

use s1post_local::now;
use s1post_runner::{ItemInfo, Source};
use s1post_script::LogLevel;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::request::{
    Failure,
    report::{HopView, ScriptProblem, TestView},
};
use crate::{
    ApiError, AppEvent,
    ctx::Ctx,
    route::{Nothing, Route},
    space::lock,
};

/// Lines kept. Older ones are dropped so a long day does not bloat memory.
pub(crate) const KEEP: usize = 5000;

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("console.list", list),
        Route::new("console.clear", clear),
        Route::new("console.save", save),
    ]
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ConsoleEntry {
    pub id: u64,
    pub at: i64,
    /// The send or run that produced this line.
    pub send: String,
    pub item: Option<String>,
    pub name: Option<String>,
    pub body: ConsoleBody,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ConsoleBody {
    Log {
        level: Level,
        values: Vec<Value>,
        /// `values` with secrets masked. `null` when nothing needed masking.
        masked: Option<Vec<Value>>,
    },
    Warning {
        text: String,
    },
    /// A query a script sent to a dataset.
    Query {
        dataset: String,
        source: Option<String>,
        sql: String,
        /// `null` when the query failed.
        rows: Option<u32>,
        /// Milliseconds.
        elapsed: u32,
        error: Option<String>,
    },
    /// A real call to an external store. No body or headers, since they hold tokens.
    Keystore {
        /// Connection name.
        store: String,
        /// The vault item needed.
        item: Option<String>,
        what: String,
        status: Option<u16>,
        /// Milliseconds.
        elapsed: u32,
        error: Option<String>,
    },
    ScriptError {
        problem: ScriptProblem,
    },
    TestFailed {
        test: TestView,
    },
    Traffic {
        source: TrafficSource,
        hops: Vec<HopView>,
        error: Option<Failure>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Level {
    Log,
    Info,
    Warn,
    Error,
    Debug,
}

impl From<LogLevel> for Level {
    fn from(level: LogLevel) -> Self {
        match level {
            LogLevel::Log => Self::Log,
            LogLevel::Info => Self::Info,
            LogLevel::Warn => Self::Warn,
            LogLevel::Error => Self::Error,
            LogLevel::Debug => Self::Debug,
        }
    }
}

/// What caused the exchange.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum TrafficSource {
    /// The request itself.
    Request,
    /// The probe Digest and NTLM need before authenticating.
    Login,
    /// `pm.sendRequest`.
    Script,
    /// `pm.execution.runRequest`.
    Nested,
    /// Getting or refreshing a token.
    Token,
}

impl TrafficSource {
    /// Belongs to the request itself, not sent by a script.
    pub fn is_own(self) -> bool {
        matches!(self, Self::Request | Self::Login)
    }
}

impl From<Source> for TrafficSource {
    fn from(source: Source) -> Self {
        match source {
            Source::Request => Self::Request,
            Source::Login => Self::Login,
            Source::Script => Self::Script,
            Source::Nested => Self::Nested,
            Source::Token => Self::Token,
        }
    }
}

/// Recent lines of every open workspace.
#[derive(Default)]
pub(crate) struct Console(Mutex<Lines>);

#[derive(Default)]
struct Lines {
    next: u64,
    /// With the workspace ID.
    list: VecDeque<(String, ConsoleEntry)>,
}

impl Console {
    /// Returns the ID of the line written.
    pub fn write(
        &self,
        ctx: &Ctx,
        send: &str,
        item: Option<&ItemInfo>,
        body: ConsoleBody,
    ) -> Option<u64> {
        let space = ctx.space.as_ref()?;
        let entry = {
            let mut lines = lock(&self.0);
            lines.next += 1;
            let entry = ConsoleEntry {
                id: lines.next,
                at: now(),
                send: send.to_owned(),
                item: item.map(|item| item.id.clone()),
                name: item.map(|item| item.name.clone()),
                body,
            };
            lines.list.push_back((space.id.clone(), entry.clone()));
            if lines.list.len() > KEEP {
                lines.list.pop_front();
            }
            entry
        };
        let id = entry.id;
        ctx.emit(AppEvent::Console {
            entries: vec![entry],
        });
        Some(id)
    }

    /// Replaces the content of written lines. `bodies` are by ascending ID; dropped lines are
    /// skipped.
    pub fn rewrite(&self, ctx: &Ctx, bodies: Vec<(u64, ConsoleBody)>) {
        let mut entries = vec![];
        {
            let mut lines = lock(&self.0);
            for (id, body) in bodies {
                if let Ok(place) = lines.list.binary_search_by_key(&id, |(_, entry)| entry.id) {
                    let (_, entry) = &mut lines.list[place];
                    if entry.body != body {
                        entry.body = body;
                        entries.push(entry.clone());
                    }
                }
            }
        }
        if !entries.is_empty() {
            ctx.emit(AppEvent::Console { entries });
        }
    }
}

async fn list(ctx: Ctx, _: Nothing) -> Result<Vec<ConsoleEntry>, ApiError> {
    let id = &ctx.space()?.id;
    let lines = lock(&ctx.app.console().0);
    let mine = lines.list.iter().filter(|(space, _)| space == id);
    Ok(mine.map(|(_, entry)| entry.clone()).collect())
}

async fn clear(ctx: Ctx, _: Nothing) -> Result<(), ApiError> {
    let id = &ctx.space()?.id;
    lock(&ctx.app.console().0)
        .list
        .retain(|(space, _)| space != id);
    Ok(())
}

#[derive(Deserialize, TS)]
struct SaveConsole {
    path: PathBuf,
    /// Shown lines, as text.
    text: String,
}

async fn save(_: Ctx, params: SaveConsole) -> Result<(), ApiError> {
    let SaveConsole { path, text } = params;
    tokio::fs::write(&path, text)
        .await
        .map_err(|error| ApiError::refused(format!("could not write {}: {error}", path.display())))
}
