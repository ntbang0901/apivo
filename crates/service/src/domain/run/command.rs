//! Builds the `s1post run` command for the same choices as on screen, for CI.

mod needs;
mod shell;

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use s1post_model::Collection;
use s1post_runner::{Selection, places};
use s1post_store::{
    Doc, Picked, RunBeyond, RunConfig, RunCookies, RunRows, RunStop, StoreError, Tree, UrlRules,
    VariableDoc, Workspace, collection_to_model,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::course::{Course, Leg};
use crate::{ApiError, AppSettings, ctx::Ctx, settings::ProxyMode};
use needs::Needs;
use shell::Line;

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct ShowCommand {
    targets: Vec<String>,
    config: RunConfig,
    environment: Option<String>,
    /// Also write a JUnit report for CI.
    #[serde(default)]
    junit: bool,
}

/// What this command does differently from running in the app.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub(super) enum RunCommandGap {
    /// Secret variables are not in the file. The command takes them from environment variables of
    /// the machine running it.
    Secrets {
        variables: Vec<String>,
    },
    /// Variables with local values here; the command line only sees file values.
    LocalValues {
        variables: Vec<String>,
    },
    /// Questions that need an answer and have no default. The command takes it from an environment
    /// variable.
    Questions {
        names: Vec<String>,
        variables: Vec<String>,
    },
    /// Questions with a default. The command passes no `--answer` for them.
    Presets {
        names: Vec<String>,
    },
    /// Vault items. The machine needs a vault with exactly these names.
    Vault {
        names: Vec<String>,
        /// Scripts also read items whose names are only known at run time.
        unlisted: bool,
    },
    /// The command lets every script use the vault.
    VaultScripts,
    /// Profiles that must be in `~/.aws` on that machine.
    Aws {
        profiles: Vec<String>,
    },
    /// A request needs browser sign-in, and nobody is there on that machine.
    Logins {
        requests: Vec<String>,
    },
    /// Running folders concurrently only exists in saved run setups.
    Together,
    /// One command per collection, so variables do not carry to the next.
    Split,
    /// Cookies in the app do not carry over.
    Cookies,
    Proxy,
    Certificates,
    /// Data files outside the workspace, which other machines will not have.
    DataOutside,
}

#[derive(Debug, Serialize, TS)]
pub(super) struct RunCommand {
    /// The command must run from this directory.
    folder: String,
    command: String,
    gaps: Vec<RunCommandGap>,
}

/// Everything of this run is in workspace files.
struct Found {
    course: Course,
    /// The directory of each collection.
    homes: Vec<PathBuf>,
    environment: Option<PathBuf>,
    rows: Option<RowsNamed>,
    needs: Needs,
    /// The values of each `--use-mock` flag.
    mocks: Vec<String>,
}

/// Dataset and view of `config.rows`, as the command line understands them.
struct RowsNamed {
    dataset: PathBuf,
    view: String,
    /// The dataset reads files outside the workspace.
    outside: bool,
}

impl RowsNamed {
    fn of(files: &Workspace, from: &RunRows) -> Result<Self, StoreError> {
        let entry = files.get(&from.dataset)?;
        let Doc::Dataset(doc) = entry.doc.as_ref() else {
            return Err(StoreError::NotFound(from.dataset.clone()));
        };
        // Names read better than IDs, unless one equals another view's ID.
        let view = doc
            .view(&from.view)
            .filter(|view| {
                doc.view(&view.name)
                    .is_some_and(|named| named.id == view.id)
            })
            .map_or(&from.view, |view| &view.name);
        Ok(Self {
            dataset: entry.path.clone(),
            view: view.clone(),
            outside: doc
                .sources
                .iter()
                .any(|source| Path::new(&source.path).is_absolute()),
        })
    }
}

impl Found {
    fn read(files: &Workspace, params: &ShowCommand) -> Result<Self, StoreError> {
        let environment = match &params.config.environment {
            Some(own) => Some(own.as_str()).filter(|id| !id.is_empty()),
            None => params.environment.as_deref(),
        };
        let course = Course::read(files, &params.targets, &params.config, environment)?;
        let path = |id: &str| Ok::<_, StoreError>(files.get(id)?.path.clone());
        let home = |leg: &Leg| path(&leg.tree.id).map(|file| file.with_file_name(""));
        Ok(Self {
            homes: course.legs.iter().map(home).collect::<Result<_, _>>()?,
            environment: environment.map(path).transpose()?,
            rows: (params.config.rows.as_ref())
                .map(|from| RowsNamed::of(files, from))
                .transpose()?,
            needs: Needs::read(files, &course.legs)?,
            mocks: params
                .config
                .mocks
                .iter()
                .map(|wanted| {
                    let name = files.get(&wanted.mock)?.doc.name();
                    let same = files
                        .mocks()
                        .iter()
                        .filter(|id| files.get(id).is_ok_and(|entry| entry.doc.name() == name));
                    // The command line cannot choose between two same-named mocks.
                    let mock = if same.count() > 1 { &wanted.mock } else { name };
                    let whole = format!("{} {mock} {}", wanted.url.trim(), wanted.scenario.trim());
                    Ok::<_, StoreError>(whole.trim_end().to_owned())
                })
                .collect::<Result<_, _>>()?,
            course,
        })
    }
}

pub(super) async fn show(ctx: Ctx, params: ShowCommand) -> Result<RunCommand, ApiError> {
    let params = Arc::new(params);
    let own = params.clone();
    let found = ctx.files(move |files| Found::read(files, &own)).await?;
    if found.course.legs.is_empty() {
        return Err(ApiError::refused("there is no request to run"));
    }
    ctx.blocking(move |ctx| build(ctx, &params, &found)).await
}

fn build(ctx: &Ctx, params: &ShowCommand, found: &Found) -> Result<RunCommand, ApiError> {
    let ShowCommand {
        targets, config, ..
    } = params;
    let legs = &found.course.legs;
    let root = &ctx.space()?.root;
    let place = |path: &Path| {
        let path = path.strip_prefix(root).unwrap_or(path);
        path.to_string_lossy().trim_end_matches('/').to_owned()
    };
    let settings = ctx.app.settings();
    let mut gaps = vec![];
    let secrets = variables(ctx, legs, &mut gaps)?;
    let needs = &found.needs;
    let answers = asked(&needs.questions, &secrets);
    let saved = saved(legs, params);
    let as_is = config.order.is_empty() && config.skip.is_empty();
    let whole = as_is && legs.iter().all(|leg| targets.contains(&leg.tree.id));
    // Request names only mean something within one collection, so partial selections give one
    // command per collection.
    let one_line = whole || saved.is_some() || legs.len() == 1;
    let size = if one_line { legs.len() } else { 1 };
    if !one_line {
        gaps.push(RunCommandGap::Split);
    }
    let mut lines = vec![];
    for (at, group) in legs.chunks(size).enumerate() {
        let mut line = Line::new("s1post run");
        let homes = &found.homes[at * size..][..group.len()];
        homes.iter().for_each(|home| line.value(&place(home)));
        match saved {
            Some(name) => line.flag("--run", name),
            None => {
                if !whole {
                    items(&mut line, &group[0], params);
                }
                choices(&mut line, config);
                if let Some(rows) = &found.rows {
                    line.flag("--iteration-data-dataset", &place(&rows.dataset));
                    line.flag("--iteration-data-view", &rows.view);
                    for param in config.rows.iter().flat_map(|from| &from.params) {
                        line.flag("--iteration-data-param", param);
                    }
                }
                for mock in &found.mocks {
                    line.flag("--use-mock", mock);
                }
            }
        }
        let environment = found.environment.as_ref();
        if let Some(path) = environment.filter(|_| saved.is_none() || config.environment.is_none())
        {
            line.flag("-e", &place(path));
        }
        for (name, holder) in &secrets {
            line.variable(name, holder);
        }
        for (name, holder) in &answers {
            line.answer(name, holder);
        }
        if needs.vault_scripts {
            line.switch("--allow-vault-scripts");
        }
        // This flag overrides every request's profile, so only add it when the whole run uses one.
        if let Some(profile) = needs.aws.first().filter(|_| needs.aws.len() == 1) {
            line.flag("--aws-profile", profile);
        }
        network(&mut line, &settings);
        if params.junit {
            let number = if at > 0 {
                format!("-{}", at + 1)
            } else {
                String::new()
            };
            line.flag("--report", &format!("junit=s1post-junit{number}.xml"));
        }
        lines.push(line.finish());
    }
    let beside = !config.together.is_empty() || !config.together_tags.is_empty();
    let missing = [
        (beside && saved.is_none(), RunCommandGap::Together),
        (
            Path::new(&config.data).is_absolute()
                || found.rows.as_ref().is_some_and(|rows| rows.outside),
            RunCommandGap::DataOutside,
        ),
        (
            config.cookies == RunCookies::Shared
                && !ctx.space()?.cookies(&ctx.app)?.all().is_empty(),
            RunCommandGap::Cookies,
        ),
        (
            settings.proxy.mode == ProxyMode::Custom,
            RunCommandGap::Proxy,
        ),
        (
            settings.certificates.iter().any(|one| one.enabled),
            RunCommandGap::Certificates,
        ),
    ];
    gaps.extend(needs.gaps(answers));
    gaps.extend(
        missing
            .into_iter()
            .filter_map(|(is_missing, gap)| is_missing.then_some(gap)),
    );
    Ok(RunCommand {
        folder: root.to_string_lossy().into_owned(),
        command: lines.join(" &&\n"),
        gaps,
    })
}

/// Secret variables in use, with the environment variable that will hold each value.
fn variables(
    ctx: &Ctx,
    legs: &[Leg],
    gaps: &mut Vec<RunCommandGap>,
) -> Result<Vec<(String, String)>, ApiError> {
    let mut secrets: Vec<(String, String)> = vec![];
    let mut local = vec![];
    for leg in legs {
        let shared = leg.layers.environments.iter().chain([&leg.layers.globals]);
        for layer in shared.chain(&leg.layers.collection) {
            let own = ctx.db().local_values(&ctx.space()?.id, &layer.id)?;
            let differs = |variable: &&VariableDoc| {
                let own = own.get(&variable.name).and_then(Option::as_ref);
                own.is_some() && own != variable.value.as_ref()
            };
            for variable in layer.variables.iter().filter(|variable| variable.enabled) {
                let name = &variable.name;
                // Vault-backed values already name their source in the file; the other machine only
                // needs the vault.
                if variable.secret && variable.vault_item().is_some() {
                    continue;
                }
                if variable.secret && !secrets.iter().any(|(known, _)| known == name) {
                    secrets.push((name.clone(), shell::holder(name, &secrets)));
                } else if !variable.secret && differs(&variable) && !local.contains(name) {
                    local.push(name.clone());
                }
            }
        }
    }
    if !secrets.is_empty() {
        gaps.push(RunCommandGap::Secrets {
            variables: secrets.iter().map(|(_, holder)| holder.clone()).collect(),
        });
    }
    if !local.is_empty() {
        gaps.push(RunCommandGap::LocalValues { variables: local });
    }
    Ok(secrets)
}

/// Each question with the environment variable holding its answer, not clashing with secret
/// variables.
fn asked(questions: &[String], secrets: &[(String, String)]) -> Vec<(String, String)> {
    let mut taken = secrets.to_vec();
    for name in questions {
        let holder = shell::holder(name, &taken);
        taken.push((name.clone(), holder));
    }
    taken.split_off(secrets.len())
}

/// The saved run setup name, while the screen still matches it.
fn saved<'a>(legs: &'a [Leg], params: &ShowCommand) -> Option<&'a str> {
    let [leg] = legs else {
        return None;
    };
    let Doc::Collection(doc) = leg.tree.doc.as_ref() else {
        return None;
    };
    let own = doc.runs.iter().find(|run| {
        let whole = [leg.tree.id.clone()];
        let items = if run.items.is_empty() {
            &whole[..]
        } else {
            &run.items
        };
        let same = RunConfig {
            items: run.items.clone(),
            ..params.config.clone()
        };
        !run.name.is_empty() && **run == same && items == params.targets
    });
    own.map(|run| run.name.as_str())
}

fn items(line: &mut Line, leg: &Leg, params: &ShowCommand) {
    let collection = collection_to_model(&leg.tree);
    let RunConfig { order, skip, .. } = &params.config;
    if order.is_empty() && skip.is_empty() {
        for id in params.targets.iter().filter(|id| **id != leg.tree.id) {
            if let Some(path) = path_to(&leg.tree, id) {
                line.flag("--folder", &named(&collection, id, &path));
            }
        }
        return;
    }
    for Picked { id, name, path, .. } in &leg.picks {
        let path = [&path[1..], std::slice::from_ref(name)].concat().join("/");
        line.flag("-i", &named(&collection, id, &path));
    }
}

/// A folder or request path without the collection name.
fn path_to(tree: &Tree, id: &str) -> Option<String> {
    tree.children.iter().find_map(|child| {
        let name = child.doc.name();
        if child.id == id {
            return Some(name.to_owned());
        }
        path_to(child, id).map(|inside| format!("{name}/{inside}"))
    })
}

/// A path reads better than an ID, but is used only when it points at one place.
fn named(collection: &Collection, id: &str, path: &str) -> String {
    let at = |key: &str| places(collection, &Selection::InOrder(vec![key.to_owned()])).ok();
    match at(path) == at(id) && !path.starts_with('-') {
        true => path.to_owned(),
        false => id.to_owned(),
    }
}

fn choices(line: &mut Line, config: &RunConfig) {
    let millis = |value: u32| match value % 1000 {
        0 => format!("{}s", value / 1000),
        _ => format!("{value}ms"),
    };
    config.tags.iter().for_each(|tag| line.flag("--tag", tag));
    config
        .skip_tags
        .iter()
        .for_each(|tag| line.flag("--skip-tag", tag));
    if !config.data.is_empty() {
        line.flag("-d", &config.data);
    }
    if let Some(count) = config.iterations {
        line.flag("-n", &count.to_string());
    }
    match config.beyond {
        RunBeyond::Last => {}
        RunBeyond::Loop => line.flag("--when-rows-end", "loop"),
        RunBeyond::Stop => line.flag("--when-rows-end", "stop"),
    }
    if config.delay_ms > 0 {
        line.flag("--delay-request", &millis(config.delay_ms));
    }
    if config.timeout_ms > 0 {
        line.flag("--timeout", &millis(config.timeout_ms));
    }
    match config.stop {
        RunStop::Never => {}
        RunStop::OnFailure => line.flag("--bail", "failure"),
        RunStop::OnError => line.flag("--bail", "folder"),
    }
    if config.retry_times > 0 {
        line.flag("--retry", &config.retry_times.to_string());
        line.flag("--retry-delay", &millis(config.retry_wait_ms));
        if config.retry_on_error_status {
            line.switch("--retry-on-error-status");
        }
    }
    if config.threads > 1 {
        line.flag("--threads", &config.threads.to_string());
        if config.threads_share_cookies {
            line.switch("--share-cookies");
        }
    }
}

/// App-wide settings that change how sends work and are not in workspace files.
fn network(line: &mut Line, settings: &AppSettings) {
    let send = &settings.send;
    if send.verify_tls == Some(false) {
        line.switch("-k");
    }
    if send.follow_redirects == Some(false) {
        line.switch("--ignore-redirects");
    }
    if settings.proxy.mode == ProxyMode::Off {
        line.switch("--no-proxy");
    }
    if send.use_cookies == Some(false) {
        line.switch("--no-cookies");
    }
    if send.url_rules == Some(UrlRules::Old) {
        line.flag("--url-rules", "old");
    }
    if let Some(limit) = send.timeout_ms.filter(|limit| *limit > 0) {
        line.flag("--timeout-request", &format!("{limit}ms"));
    }
    if settings.script_timeout_ms > 0 {
        line.flag(
            "--timeout-script",
            &format!("{}ms", settings.script_timeout_ms),
        );
    }
}
