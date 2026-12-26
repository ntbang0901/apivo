//! Chuẩn bị một lần chạy. Có gì sai thì báo ngay ở đây, trước khi gửi request nào.

use std::{collections::HashMap, sync::Arc, time::Duration};

use s1post_cookies::Jar;
use s1post_core::Scope;
use s1post_local::{NewRun, now};
use s1post_model::Collection;
use s1post_runner::{Parallel, Pick, Retry, RunOptions, Selection};
use s1post_store::{Picked, RunConfig, RunCookies, RunStop, collection_to_model};
use serde::Deserialize;
use ts_rs::TS;

use super::{
    course::{Course, Leg},
    data,
    drive::{Drive, Stage},
    result::{RunCounts, RunEntry, RunItemInfo, RunPick, RunSetup, RunSource, RunState},
};
use crate::{ApiError, AppEvent, ErrorCode, ctx::Ctx, domain::request, network};

/// Nhiều hơn thế này thì chính máy gửi trở thành chỗ nghẽn.
const THREADS: u32 = 100;
/// Tên đầy đủ của từng này thứ được chọn, còn lại chỉ đếm.
const NAMED: usize = 2;

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct StartRun {
    /// ID của collection, folder và request sẽ chạy.
    targets: Vec<String>,
    config: RunConfig,
    /// Môi trường đang bật, dùng khi `config` không chọn môi trường riêng.
    environment: Option<String>,
    /// Chỉ chạy những chỗ này, ví dụ những chỗ hỏng của lần trước.
    only: Option<Vec<RunPick>>,
}

/// Trả về ngay khi bắt đầu. Kết quả tới dần qua sự kiện.
pub(super) async fn start(ctx: Ctx, params: StartRun) -> Result<RunEntry, ApiError> {
    let StartRun {
        targets,
        config,
        environment,
        only,
    } = params;
    let space = ctx.space()?.clone();
    let environment = match config.environment.clone() {
        Some(own) => Some(own).filter(|id| !id.is_empty()),
        None => environment,
    };
    let course = {
        let (targets, config, environment) = (targets.clone(), config.clone(), environment.clone());
        ctx.files(move |files| Course::read(files, &targets, &config, environment.as_deref()))
            .await
            .map_err(|error| match error.code {
                ErrorCode::NotFound => {
                    ApiError::refused("môi trường đã chọn để chạy không còn nữa")
                }
                _ => error,
            })?
    };
    let rows = match config.data.trim() {
        "" => vec![],
        path => {
            let (root, path) = (space.root.clone(), path.to_owned());
            tokio::task::spawn_blocking(move || data::rows(&root, &path)).await??
        }
    };
    let iterations = config.iterations.unwrap_or(rows.len() as u32).max(1);
    let only: Vec<RunPick> = only
        .unwrap_or_default()
        .into_iter()
        .filter(|pick| pick.iteration < iterations)
        .collect();

    let mut items: Vec<RunItemInfo> = vec![];
    let mut stages = vec![];
    let mut planned = 0;
    for leg in course.legs {
        let picks = laps(&leg, &only);
        if !only.is_empty() && picks.is_empty() {
            continue;
        }
        let laps = match picks.is_empty() {
            true => leg.picks.len() * iterations as usize,
            false => picks.iter().map(|pick| pick.items.len()).sum(),
        };
        planned = u32::try_from(laps).map_or(u32::MAX, |laps| laps.saturating_add(planned));
        let first = items.len() as u32;
        items.extend(leg.picks.iter().map(|pick| RunItemInfo {
            id: Some(pick.id.clone()),
            name: pick.name.clone(),
            method: pick.method.clone(),
            path: pick.path.clone(),
        }));
        stages.push(stage(&ctx, leg, picks, first, &config, &rows, iterations));
    }
    if stages.is_empty() {
        return Err(ApiError::refused(match only.is_empty() {
            true => "không có request nào để chạy",
            false => "những request cần chạy lại không còn nữa",
        }));
    }
    let runner = match config.cookies {
        RunCookies::Shared => space.runner(&ctx.app)?,
        RunCookies::Own => space.runner_with(&ctx.app, Arc::new(Jar::new()))?,
    };
    let counts = RunCounts {
        planned,
        ..RunCounts::default()
    };
    let limit = config.timeout_ms;
    let new = NewRun {
        at: now(),
        name: title(&course.names),
        targets,
        environment,
        environment_name: course.environment_name,
        source: RunSource::App.name().into(),
        state: RunState::Running.name().into(),
        config: serde_json::to_value(RunSetup {
            config: config.clone(),
            only,
            iterations,
        })?,
        items: serde_json::to_value(&items)?,
        counts: serde_json::to_value(counts)?,
    };
    let entry = ctx
        .blocking(move |ctx| {
            let space = &ctx.space()?.id;
            let run = ctx.db().start_run(space, &new)?;
            super::past::entry(ctx, run)
        })
        .await?;
    ctx.emit(AppEvent::RunStarted {
        entry: entry.clone(),
    });
    let drive = Drive {
        stop: ctx.app.runs().begin(entry.id, &space.id),
        run: entry.id,
        ctx,
        runner,
        stages,
        config,
        counts,
        limit: (limit > 0).then(|| Duration::from_millis(limit.into())),
    };
    tokio::spawn(drive.go());
    Ok(entry)
}

/// Gom các chỗ cần chạy theo vòng, vòng trước đứng trước.
fn laps(leg: &Leg, only: &[RunPick]) -> Vec<Pick> {
    let mut found: Vec<Pick> = vec![];
    for pick in only {
        if !leg.picks.iter().any(|own| own.id == pick.item) {
            continue;
        }
        let known = found.iter_mut().find(|lap| lap.iteration == pick.iteration);
        match known {
            Some(lap) if lap.items.contains(&pick.item) => {}
            Some(lap) => lap.items.push(pick.item.clone()),
            None => found.push(Pick {
                iteration: pick.iteration,
                items: vec![pick.item.clone()],
            }),
        }
    }
    found.sort_by_key(|lap| lap.iteration);
    found
}

fn stage(
    ctx: &Ctx,
    leg: Leg,
    picks: Vec<Pick>,
    first: u32,
    config: &RunConfig,
    rows: &[Scope],
    iterations: u32,
) -> Stage {
    let collection = collection_to_model(&leg.tree);
    let settings = ctx.app.settings();
    let ids = |picked: &dyn Fn(&&Picked) -> bool| {
        let chosen = leg.picks.iter().filter(picked);
        chosen.map(|pick| pick.id.clone()).collect::<Vec<_>>()
    };
    Stage {
        places: places(&collection, &leg, first),
        options: RunOptions {
            selection: Selection::InOrder(ids(&|_| true)),
            data: rows.to_vec(),
            iterations: Some(iterations),
            picks,
            parallel: Parallel {
                threads: config.threads.clamp(1, THREADS),
                together: ids(&|pick| pick.beside),
                shared_cookies: config.threads_share_cookies,
            },
            delay: Duration::from_millis(config.delay_ms.into()),
            limits: network::limits(&settings),
            settings: request::defaults(&settings),
            stop_on_failure: config.stop == RunStop::OnFailure,
            stop_on_error: config.stop == RunStop::OnError,
            retry: (config.retry_times > 0).then(|| Retry {
                times: config.retry_times,
                wait: Duration::from_millis(config.retry_wait_ms.into()),
                on_error_status: config.retry_on_error_status,
            }),
            ..RunOptions::default()
        },
        collection,
        leg,
    }
}

/// Từ vị trí của request trong collection sang vị trí trong danh sách của lần chạy.
fn places(collection: &Collection, leg: &Leg, first: u32) -> HashMap<usize, u32> {
    let chosen: HashMap<&str, u32> = (first..)
        .zip(&leg.picks)
        .map(|(place, pick)| (pick.id.as_str(), place))
        .collect();
    let items = s1post_runner::items(collection);
    let place = |(index, item): (usize, &&s1post_model::Item)| {
        Some((index, *chosen.get(item.id.as_deref()?)?))
    };
    items.iter().enumerate().filter_map(place).collect()
}

fn title(names: &[String]) -> String {
    let shown = names[..names.len().min(NAMED)].join(", ");
    match names.len().saturating_sub(NAMED) {
        0 => shown,
        more => format!("{shown} +{more}"),
    }
}
