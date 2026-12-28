//! Prepares a run. Anything wrong is reported here, before any request is sent.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::Arc,
    time::Duration,
};

use s1post_cookies::Jar;
use s1post_core::Scopes;
use s1post_dynamic::expression::Question;
use s1post_local::{NewRun, now};
use s1post_model::Collection;
use s1post_runner::{Ahead, Beyond, Datasets, Parallel, Pick, Retry, Rows, RunOptions, Selection};
use s1post_store::{Doc, Picked, RunBeyond, RunConfig, RunCookies, RunStop, collection_to_model};
use serde::{Deserialize, Serialize};
use tokio::sync::oneshot;
use ts_rs::TS;

use super::{
    course::{Course, Leg},
    data,
    drive::{Drive, Stage},
    mocked::Mocked,
    result::{
        RunCounts, RunEntry, RunItemInfo, RunPick, RunSetup, RunSource, RunState, RunTrigger,
    },
};
use crate::{
    ApiError, AppEvent, ErrorCode,
    ctx::Ctx,
    domain::{
        asks::Replies,
        cookies::RunCookieGate,
        dataset,
        request::{
            self, Everywhere,
            questions::{self as asked, Asked},
        },
        vault::{Owner, RunVault},
    },
    network,
};

/// More than this and the sending machine becomes the bottleneck.
const THREADS: u32 = 100;
/// Full names for this many chosen things; the rest are only counted.
const NAMED: usize = 2;

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(crate) struct StartRun {
    /// IDs of the collections, folders and requests to run.
    targets: Vec<String>,
    config: RunConfig,
    /// The active environment, used when `config` chooses none.
    environment: Option<String>,
    /// Run only these, such as the previous run's failures.
    only: Option<Vec<RunPick>>,
    /// Answers to the questions of `run.questions`. Not saved.
    answers: Option<HashMap<String, String>>,
}

impl StartRun {
    /// Run exactly what the monitor records: ignore the active environment and ask nothing up
    /// front.
    pub fn of_monitor(targets: Vec<String>, config: RunConfig) -> Self {
        Self {
            targets,
            config,
            environment: None,
            only: None,
            answers: None,
        }
    }
}

/// This run belongs to a monitor.
pub(crate) struct By {
    pub monitor: String,
    pub trigger: RunTrigger,
    pub slot: Option<i64>,
}

/// Returns as soon as it starts. Results arrive by events.
pub(super) async fn start(ctx: Ctx, params: StartRun) -> Result<RunEntry, ApiError> {
    let (entry, _) = launch(ctx, params, None).await?;
    Ok(entry)
}

/// Starts a run. A caller needing to know when it ends waits on the receiver, which errors when the
/// ending could not be written.
pub(crate) async fn launch(
    ctx: Ctx,
    params: StartRun,
    by: Option<By>,
) -> Result<(RunEntry, oneshot::Receiver<RunEntry>), ApiError> {
    let targets = params.targets.clone();
    let Ready {
        stages,
        items,
        planned,
        name,
        environment,
        environment_name,
        jar,
        setup,
        replies,
    } = Ready::new(&ctx, params).await?;
    let mocked = Mocked::start(&ctx, &setup.config.mocks).await?;
    let space = ctx.space()?.clone();
    let runner = match jar {
        None => space.runner(&ctx.app)?,
        Some(jar) => space.runner_with(&ctx.app, jar)?,
    };
    let counts = RunCounts {
        planned,
        ..RunCounts::default()
    };
    let config = setup.config.clone();
    let limit = config.timeout_ms;
    let new = NewRun {
        at: now(),
        name,
        targets,
        environment: environment.clone(),
        environment_name,
        source: RunSource::App.name().into(),
        state: RunState::Running.name().into(),
        config: serde_json::to_value(setup)?,
        items: serde_json::to_value(&items)?,
        counts: serde_json::to_value(counts)?,
        trigger: by.as_ref().map(|by| by.trigger.name().to_owned()),
        slot: by.as_ref().and_then(|by| by.slot),
        monitor: by.map(|by| by.monitor),
    };
    let entry = ctx
        .blocking(move |ctx| {
            let space = &ctx.space()?.id;
            let run = ctx.db().start_run(space, &new)?;
            super::past::entry(ctx, run)
        })
        .await?;
    // From here every question of this run says which run it belongs to.
    let _ = replies.run.set(entry.id);
    let _ = replies.vault.outside.send.set(format!("run-{}", entry.id));
    ctx.emit(AppEvent::RunStarted {
        entry: entry.clone(),
    });
    let (done, finished) = oneshot::channel();
    let drive = Drive {
        done,
        stop: ctx.app.runs().begin(entry.id, &space.id),
        run: entry.id,
        ctx,
        runner,
        stages,
        mocked,
        environment,
        config,
        counts,
        limit: (limit > 0).then(|| Duration::from_millis(limit.into())),
        replies,
    };
    tokio::spawn(drive.go());
    Ok((entry, finished))
}

/// A run's part in one collection, variables read but nothing sent.
pub(crate) struct Planned {
    /// Collection ID, or a standalone request ID.
    pub owner: String,
    /// The display name of `owner`.
    pub owner_name: String,
    pub collection: Collection,
    pub scopes: Scopes,
    pub data: Rows,
    /// IDs of the chosen requests.
    pub chosen: HashSet<String>,
    pub ahead: Ahead,
}

/// What this run will need.
pub(crate) async fn preview(ctx: &Ctx, params: StartRun) -> Result<Vec<Planned>, ApiError> {
    let ready = Ready::new(ctx, params).await?;
    let mut found = vec![];
    for mut stage in ready.stages {
        let scopes = stage.fill(ctx)?;
        let owner = stage.leg.tree.id.clone();
        let owner_name = stage.leg.tree.doc.name().to_owned();
        let chosen = stage.leg.picks.iter().map(|pick| pick.id.clone()).collect();
        let data = stage.options.data.clone();
        let ahead = asked::beforehand(ctx, &stage.collection, stage.options)?;
        found.push(Planned {
            owner,
            owner_name,
            collection: stage.collection,
            scopes,
            data,
            chosen,
            ahead,
        });
    }
    Ok(found)
}

/// Questions to ask before running. Each is asked once for the whole run.
pub(super) async fn questions(ctx: Ctx, params: StartRun) -> Result<Vec<Asked>, ApiError> {
    let ready = Ready::new(&ctx, params).await?;
    let mut found: Vec<Question> = vec![];
    for mut stage in ready.stages {
        stage.fill(&ctx)?;
        for question in asked::wanted(&ctx, &stage.collection, stage.options)? {
            if !found.iter().any(|old| old.name == question.name) {
                found.push(question);
            }
        }
    }
    Ok(found.into_iter().map(Asked::from).collect())
}

#[derive(Serialize, TS)]
pub(super) struct RunSize {
    /// Expected number of sends.
    requests: u32,
    iterations: u32,
}

/// How large this run is, to confirm before it touches a real environment.
pub(super) async fn size(ctx: Ctx, params: StartRun) -> Result<RunSize, ApiError> {
    let ready = Ready::new(&ctx, params).await?;
    let only = &ready.setup.only;
    let rounds: HashSet<u32> = only.iter().map(|pick| pick.iteration).collect();
    Ok(RunSize {
        requests: ready.planned,
        iterations: match only.is_empty() {
            true => ready.setup.iterations,
            false => rounds.len() as u32,
        },
    })
}

/// A prepared run with nothing sent yet.
struct Ready {
    stages: Vec<Stage>,
    items: Vec<RunItemInfo>,
    /// Expected number of sends.
    planned: u32,
    name: String,
    environment: Option<String>,
    environment_name: String,
    /// The run's own cookie jar. `None` means the app's shared one.
    jar: Option<Arc<Jar>>,
    setup: RunSetup,
    replies: Replies,
}

impl Ready {
    async fn new(ctx: &Ctx, params: StartRun) -> Result<Self, ApiError> {
        let StartRun {
            targets,
            config,
            environment,
            only,
            answers,
        } = params;
        let environment = match config.environment.clone() {
            Some(own) => Some(own).filter(|id| !id.is_empty()),
            None => environment,
        };
        let course = {
            let (config, environment) = (config.clone(), environment.clone());
            ctx.files(move |files| Course::read(files, &targets, &config, environment.as_deref()))
                .await
                .map_err(|error| match error.code {
                    ErrorCode::NotFound => {
                        ApiError::refused("the environment chosen for the run no longer exists")
                    }
                    _ => error,
                })?
        };
        let rows = match (&config.rows, config.data.trim()) {
            (None, "") => Rows::default(),
            (None, path) => {
                let (root, path) = (ctx.space()?.root.clone(), path.to_owned());
                let rows = tokio::task::spawn_blocking(move || data::rows(&root, &path));
                rows.await??.into()
            }
            (Some(from), "") => dataset::run_rows(ctx, from, None, environment.clone()).await?,
            (Some(_), _) => {
                return Err(ApiError::refused(
                    "iteration data can come from one place only: a file or a dataset",
                ));
            }
        };
        let beyond = match config.beyond {
            RunBeyond::Last => Beyond::Last,
            RunBeyond::Loop => Beyond::Loop,
            RunBeyond::Stop => Beyond::Stop,
        };
        let iterations = rows.laps(config.iterations, beyond).max(1);
        let only: Vec<RunPick> = only
            .unwrap_or_default()
            .into_iter()
            .filter(|pick| pick.iteration < iterations)
            .collect();
        let jar = (config.cookies == RunCookies::Own).then(|| Arc::new(Jar::new()));
        let answers = answers.unwrap_or_default();
        let replies = Replies::default();
        let mut everywhere = Everywhere::new(ctx, environment.clone(), answers, replies.clone());
        everywhere.jar.clone_from(&jar);
        everywhere.keeps_variables = config.keep_variables;
        let common = Common {
            datasets: dataset::script_datasets(ctx),
            names: Arc::new(s1post_dataset::ids(dataset::dataset_names(ctx))),
            ctx,
            config: &config,
            rows,
            beyond,
            iterations,
            everywhere,
            replies,
        };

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
            stages.push(common.stage(leg, picks, first));
        }
        if stages.is_empty() {
            return Err(ApiError::refused(match only.is_empty() {
                true => "there is no request to run",
                false => "the requests to run again no longer exist",
            }));
        }
        let replies = common.replies;
        Ok(Self {
            replies,
            stages,
            items,
            planned,
            name: title(&course.names),
            environment,
            environment_name: course.environment_name,
            jar,
            setup: RunSetup {
                config,
                only,
                iterations,
            },
        })
    }
}

/// Groups places to run by iteration, earlier iterations first.
fn laps(leg: &Leg, only: &[RunPick]) -> Vec<Pick> {
    let own: HashSet<&str> = leg.picks.iter().map(|own| own.id.as_str()).collect();
    let mut seen = HashSet::new();
    let mut laps: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    for RunPick { item, iteration } in only {
        if own.contains(item.as_str()) && seen.insert((iteration, item)) {
            laps.entry(*iteration).or_default().push(item.clone());
        }
    }
    laps.into_iter()
        .map(|(iteration, items)| Pick { iteration, items })
        .collect()
}

/// What is the same for every collection of a run.
struct Common<'a> {
    ctx: &'a Ctx,
    config: &'a RunConfig,
    rows: Rows,
    beyond: Beyond,
    iterations: u32,
    everywhere: Everywhere,
    replies: Replies,
    datasets: Option<Arc<dyn Datasets>>,
    names: Arc<HashMap<String, String>>,
}

impl Common<'_> {
    fn stage(&self, leg: Leg, picks: Vec<Pick>, first: u32) -> Stage {
        let Self { ctx, config, .. } = self;
        let collection = collection_to_model(&leg.tree);
        let settings = ctx.settings();
        let ids = |picked: &dyn Fn(&&Picked) -> bool| {
            let chosen = leg.picks.iter().filter(picked);
            chosen.map(|pick| pick.id.clone()).collect::<Vec<_>>()
        };
        let owner = Owner {
            id: leg.tree.id.clone(),
            name: leg.tree.doc.name().to_owned(),
            single: matches!(leg.tree.doc.as_ref(), Doc::Request(_)),
        };
        let vault = RunVault::new(ctx, owner.clone(), &collection).sharing(self.replies.clone());
        let gate = RunCookieGate::new(ctx, owner, &collection, self.replies.clone());
        Stage {
            places: places(&collection, &leg, first),
            options: RunOptions {
                selection: Selection::InOrder(ids(&|_| true)),
                data: self.rows.clone(),
                beyond: self.beyond,
                iterations: Some(self.iterations),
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
                answers: self.everywhere.answers.clone(),
                saved_requests: Some(Arc::new(self.everywhere.clone())),
                vault: Some(Arc::new(vault)),
                cookie_gate: Some(Arc::new(gate)),
                datasets: self.datasets.clone(),
                names: self.names.clone(),
                ..RunOptions::default()
            },
            collection,
            leg,
        }
    }
}

/// From the position in the collection to the position in the run's list.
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
