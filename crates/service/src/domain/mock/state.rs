//! `pm.state` của mock code: giữ qua các lần chạy, xem và sửa được.

use std::{collections::BTreeMap, sync::Arc, time::Duration};

use s1post_local::{Db, DbError, MockStateRow};
use s1post_mock::{Mask, Sessions, State};
use s1post_runner::MASK;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use super::record::Hidden;
use crate::{ApiError, AppEvent, app::WeakApp, ctx::Ctx};

/// Cách nhau bao lâu thì xem state đã đổi chưa. Hai lần ghi cách nhau ít nhất hai nhịp này.
const TICK: Duration = Duration::from_millis(250);

fn rows(sessions: &Sessions, mask: &Hidden) -> Vec<MockStateRow> {
    let rows = sessions.iter().flat_map(|(session, values)| {
        values.iter().map(move |(key, value)| {
            let text = value.to_string();
            let shown = mask.body(&text);
            // Che làm hỏng JSON thì bỏ cả giá trị, thay vì giữ lại phần có thể còn bí mật.
            let is_broken = shown != text && serde_json::from_str::<Value>(&shown).is_err();
            MockStateRow {
                session: mask.body(session),
                key: mask.body(key),
                value: if is_broken {
                    format!("\"{MASK}\"")
                } else {
                    shown
                },
            }
        })
    });
    rows.collect()
}

fn sessions(rows: Vec<MockStateRow>) -> Sessions {
    let mut all = Sessions::new();
    for row in rows {
        let value = serde_json::from_str(&row.value).unwrap_or(Value::String(row.value));
        all.entry(row.session).or_default().insert(row.key, value);
    }
    all
}

/// State đã giữ từ lần chạy trước.
pub(super) fn kept(db: &Db, workspace: &str, mock: &str) -> Result<Sessions, DbError> {
    db.mock_state(workspace, mock).map(sessions)
}

/// Nơi ghi state của một lần chạy trong app.
#[derive(Clone)]
pub(super) struct Keeper {
    pub workspace: String,
    pub mock: String,
    pub run: i64,
    pub mask: Arc<Hidden>,
}

impl Keeper {
    pub fn save(&self, db: &Db, state: &State) -> Result<(), DbError> {
        let rows = rows(&state.snapshot(), &self.mask);
        db.set_mock_state(&self.workspace, &self.mock, &rows)
    }

    /// Lúc lần chạy kết thúc: giữ state cho lần sau, và một bản theo lần chạy để xem lại.
    pub fn close(&self, db: &Db, state: &State) -> Result<(), DbError> {
        let snapshot = state.snapshot();
        let rows = rows(&snapshot, &self.mask);
        db.set_mock_state(&self.workspace, &self.mock, &rows)?;
        db.keep_mock_run_state(self.run, &serde_json::to_vec(&sessions(rows))?)
    }

    /// Ghi state và báo cho giao diện mỗi khi nó đổi, tới khi mock không còn chạy.
    pub async fn follow(self, app: WeakApp, state: Arc<State>, mut seen: u64) {
        let mut ticks = tokio::time::interval(TICK);
        let mut unsaved = 0;
        loop {
            ticks.tick().await;
            let Some(app) = app.upgrade() else { return };
            let now = state.version();
            if now != seen {
                seen = now;
                unsaved += 1;
                let id = self.mock.clone();
                app.emit(
                    Some(self.workspace.clone()),
                    AppEvent::MockStateChanged { id },
                );
                if unsaved < 2 {
                    continue;
                }
            }
            if unsaved > 0 {
                unsaved = 0;
                // Ghi hỏng thì lần đổi sau ghi lại cả state.
                let _ = self.save(app.db(), &state);
            }
        }
    }
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct MockStates {
    mock: String,
    session: Option<String>,
    /// Xem state lúc một lần chạy đã qua kết thúc.
    #[ts(optional, type = "number")]
    run: Option<i64>,
}

#[derive(Serialize, TS)]
pub(super) struct MockStateView {
    /// Phiên đang có dữ liệu. Phiên trống là phiên chung.
    sessions: Vec<String>,
    session: String,
    #[ts(type = "Record<string, unknown>")]
    values: Map<String, Value>,
}

fn view(all: &Sessions, wanted: Option<String>) -> MockStateView {
    let names: Vec<String> = all.keys().cloned().collect();
    let session = wanted
        .filter(|one| all.contains_key(one))
        .or_else(|| names.first().cloned())
        .unwrap_or_default();
    let values = all.get(&session).cloned().unwrap_or_default();
    MockStateView {
        sessions: names,
        session,
        values: values.into_iter().collect(),
    }
}

/// State để hiện lên màn hình: giá trị app biết là bí mật thì che, như bản ghi xuống đĩa.
fn shown(ctx: &Ctx, mock: &str) -> Result<Sessions, ApiError> {
    let workspace = &ctx.space()?.id;
    let (all, live) = current(ctx, mock)?;
    Ok(match (live, ctx.app.mocks().mask(workspace, mock)) {
        (Some(_), Some(mask)) => sessions(rows(&all, &mask)),
        _ => all,
    })
}

/// State đang có: của lần chạy đang sống trong app, không thì bản đã giữ.
fn current(ctx: &Ctx, mock: &str) -> Result<(Sessions, Option<Arc<State>>), ApiError> {
    let workspace = &ctx.space()?.id;
    Ok(match ctx.app.mocks().state(workspace, mock) {
        Some(state) => (state.snapshot(), Some(state)),
        None => (kept(ctx.db(), workspace, mock)?, None),
    })
}

pub(super) async fn states(ctx: Ctx, params: MockStates) -> Result<MockStateView, ApiError> {
    ctx.blocking(move |ctx| {
        let all = match params.run {
            Some(run) => {
                let bytes = ctx.db().mock_run_state(&ctx.space()?.id, run)?;
                let kept = bytes.and_then(|bytes| serde_json::from_slice(&bytes).ok());
                kept.unwrap_or_default()
            }
            None => shown(ctx, &params.mock)?,
        };
        Ok(view(&all, params.session))
    })
    .await
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct SetMockState {
    mock: String,
    session: String,
    key: String,
    /// Bỏ trống là xóa khóa này.
    #[serde(default, deserialize_with = "present")]
    #[ts(optional, type = "unknown")]
    value: Option<Value>,
}

/// `"value": null` là đặt khóa bằng null, khác với không gửi `value`.
fn present<'de, D: serde::Deserializer<'de>>(source: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(source).map(Some)
}

fn save_kept(ctx: &Ctx, mock: &str, all: &Sessions) -> Result<(), ApiError> {
    let workspace = &ctx.space()?.id;
    let rows = all.iter().flat_map(|(session, values)| {
        values.iter().map(move |(key, value)| MockStateRow {
            session: session.clone(),
            key: key.clone(),
            value: value.to_string(),
        })
    });
    ctx.db()
        .set_mock_state(workspace, mock, &rows.collect::<Vec<_>>())?;
    Ok(())
}

/// Tên thật của một khóa hay phiên đang hiện dạng đã che.
fn real_name<'a>(
    names: impl Iterator<Item = &'a String>,
    shown: String,
    mask: &Hidden,
) -> Result<String, ApiError> {
    if !shown.contains(MASK) {
        return Ok(shown);
    }
    let mut same = names.filter(|name| mask.body(name) == shown);
    match (same.next(), same.next()) {
        (Some(_), Some(_)) => Err(ApiError::refused(format!(
            "several names show as {shown} because of masked secrets, so it is unclear which one is meant"
        ))),
        (Some(name), None) => Ok(name.clone()),
        (None, _) => Ok(shown),
    }
}

pub(super) async fn set_state(ctx: Ctx, params: SetMockState) -> Result<(), ApiError> {
    ctx.blocking(move |ctx| {
        // Lưu lại đúng chữ đang hiện thì giữ giá trị thật, không ghi đè bằng phần đã che.
        let seen = shown(ctx, &params.mock)?;
        let old = seen
            .get(&params.session)
            .and_then(|all| all.get(&params.key));
        if params.value.is_some() && params.value.as_ref() == old {
            return Ok(());
        }
        let has_mask =
            |value: Option<&Value>| value.is_some_and(|one| one.to_string().contains(MASK));
        if has_mask(params.value.as_ref()) && has_mask(old) {
            return Err(ApiError::refused(format!(
                "where {MASK} shows, a secret is masked; type the real value there"
            )));
        }
        let (mut all, live) = current(ctx, &params.mock)?;
        let mut params = params;
        if let (Some(_), Some(mask)) = (&live, ctx.app.mocks().mask(&ctx.space()?.id, &params.mock))
        {
            params.session = real_name(all.keys(), params.session, &mask)?;
            if let Some(values) = all.get(&params.session) {
                params.key = real_name(values.keys(), params.key, &mask)?;
            }
        }
        let method = if params.value.is_some() {
            "set"
        } else {
            "delete"
        };
        if let Some(state) = live {
            state
                .apply(&params.session, method, Some(&params.key), params.value)
                .map_err(ApiError::refused)?;
            return Ok(());
        }
        let state = State::default();
        state.load(std::mem::take(&mut all));
        state
            .apply(&params.session, method, Some(&params.key), params.value)
            .map_err(ApiError::refused)?;
        save_kept(ctx, &params.mock, &state.snapshot())?;
        ctx.emit(AppEvent::MockStateChanged { id: params.mock });
        Ok(())
    })
    .await
}

#[derive(Deserialize, TS)]
pub(super) struct ClearMockState {
    mock: String,
}

/// Xóa state của mọi phiên.
pub(super) async fn clear_state(ctx: Ctx, params: ClearMockState) -> Result<(), ApiError> {
    ctx.blocking(move |ctx| {
        if let (_, Some(state)) = current(ctx, &params.mock)? {
            state.clear();
        }
        save_kept(ctx, &params.mock, &BTreeMap::new())?;
        ctx.emit(AppEvent::MockStateChanged { id: params.mock });
        Ok(())
    })
    .await
}
