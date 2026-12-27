//! `monitor list`: lọc, xếp và xem từng trang.

use anyhow::{Result, bail};
use s1post_store::Workspace;
use serde_json::Value;

use super::{
    args::{Health, ListArgs, Sort, State},
    columns,
    session::{self, Session, id_of, name_of},
    show::{self, Time, line, said},
};
use crate::output::print;

pub async fn list(session: &Session, args: &ListArgs, time: Time) -> Result<u8> {
    let mut all = session.monitors().await?;
    all.retain(|one| {
        let removed = !one["removedAt"].is_null();
        match args.state {
            Some(State::Removed) => removed,
            Some(State::Active) => !removed && one["enabled"] == true,
            Some(State::Paused) => !removed && one["enabled"] == false,
            None => !removed,
        }
    });
    if let Some(health) = args.health {
        let wanted = match health {
            Health::Healthy => "healthy",
            Health::Unhealthy => "unhealthy",
            Health::Unknown => "unknown",
        };
        all.retain(|one| one["health"] == wanted);
    }
    if args.collection.is_some() || args.environment.is_some() {
        let files = session.files()?;
        if let Some(typed) = &args.collection {
            let id = session::collection(&files, typed)?;
            all.retain(|one| runs_inside(&files, one, &id));
        }
        if let Some(typed) = &args.environment {
            let id = session::environment(&files, typed)?;
            all.retain(|one| one["environment"] == id.as_str());
        }
    }
    if matches!(args.sort, Sort::Next) {
        all.sort_by_key(|one| one["nextAt"].as_i64().unwrap_or(i64::MAX));
    }
    if let Some(cursor) = &args.cursor {
        let Some(at) = all.iter().position(|one| one["id"] == cursor.as_str()) else {
            bail!("danh sách đang lọc không có monitor mang ID ở --cursor");
        };
        all.drain(..=at);
    }
    let limit = args.limit.map_or(usize::MAX, |limit| limit as usize);
    let has_more = all.len() > limit;
    all.truncate(limit);
    if args.json {
        show::json(&Value::Array(all.clone()))?;
    } else if all.is_empty() {
        said(nothing(args));
        return Ok(0);
    } else {
        print(columns::table_of(session, &all, args, time)?.as_bytes())?;
    }
    if let Some(last) = all.last().filter(|_| has_more) {
        said(&format!("Còn nữa, xem tiếp: thêm --cursor {}", id_of(last)));
    }
    if args.json {
        return Ok(0);
    }
    for one in all.iter().filter(|one| !one["problem"].is_null()) {
        line(&format!(
            "{}: {}",
            name_of(one),
            show::text(&one["problem"])
        ))?;
    }
    Ok(0)
}

/// Lọc ra rỗng không có nghĩa là workspace chưa có monitor.
fn nothing(args: &ListArgs) -> &'static str {
    let filtered = args.state.is_some()
        || args.health.is_some()
        || args.collection.is_some()
        || args.environment.is_some()
        || args.cursor.is_some();
    match filtered {
        true => "Không có monitor nào khớp.",
        false => "Không có monitor nào. Tạo bằng: s1post monitor create --collection <TÊN>",
    }
}

fn runs_inside(files: &Workspace, monitor: &Value, collection: &str) -> bool {
    let targets = monitor["targets"].as_array().into_iter().flatten();
    targets
        .filter_map(Value::as_str)
        .any(|id| files.lineage(id).iter().any(|entry| entry.id == collection))
}
