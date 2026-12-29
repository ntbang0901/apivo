//! Requests in other collections of the same workspace, for `{{$response(...)}}` and `loginRequest`.

use std::{
    collections::HashMap,
    fmt,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::SystemTime,
};

use apivo_core::Scope;
use apivo_model::Settings;
use apivo_runner::{
    Answer, Datasets, Errand, Event, ItemReport, Limits, Listener, RunOptions, Runner,
    SavedRequests, Selection, Source, Vault, plain_name, split_key,
};
use apivo_store::Workspace;
use async_trait::async_trait;

use crate::{
    load, masks::Masks, report::terminal::Terminal, setup::Everyone, unreviewed, workspace,
};

/// Shared by the whole command, across every collection that runs.
pub struct Shared {
    pub runner: Arc<Runner>,
    pub masks: Masks,
    pub screen: Option<Arc<Terminal>>,
    pub vault: Arc<dyn Vault>,
    pub answers: HashMap<String, String>,
    pub limits: Limits,
    pub settings: Settings,
    pub ignore_saved_proxy: bool,
    pub datasets: Arc<dyn Datasets>,
    pub names: Arc<HashMap<String, String>>,
    /// Latest response of each request sent, by ID, to avoid signing in again in the next collection.
    pub latest: Mutex<HashMap<String, Answer>>,
}

impl Listener for Shared {
    fn on(&self, event: &Event) {
        if let Event::Traffic {
            source: Source::Request | Source::Nested,
            item,
            result: Ok(exchange),
        } = event
        {
            let answer = Answer::of(SystemTime::now(), exchange);
            lock(&self.latest).insert(item.id.clone(), answer);
        }
    }
}

/// The environment and globals that requests sent along can see and change.
type Variables = Arc<Mutex<(Scope, Scope)>>;

/// A running collection, seeing its whole workspace.
#[derive(Clone)]
pub struct Neighbours {
    shared: Arc<Shared>,
    space: Arc<Workspace>,
    variables: Variables,
}

impl fmt::Debug for Neighbours {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Neighbours").finish_non_exhaustive()
    }
}

impl Neighbours {
    pub fn new(shared: Arc<Shared>, space: Arc<Workspace>, start: (Scope, Scope)) -> Self {
        Self {
            shared,
            space,
            variables: Arc::new(Mutex::new(start)),
        }
    }

    /// Carries over to the next collection the variables set by requests sent along, except those the run changed.
    pub fn keep(&self, start: (&Scope, &Scope), after: (&mut Scope, &mut Scope)) {
        let along = lock(&self.variables);
        keep(start.0, &along.0, after.0);
        keep(start.1, &along.1, after.1);
    }
}

fn keep(start: &Scope, along: &Scope, after: &mut Scope) {
    for variable in &along.values {
        let name = &variable.key;
        if along.get(name) != start.get(name) && after.get(name) == start.get(name) {
            load::put(after, variable.clone());
        }
    }
}

#[async_trait]
impl SavedRequests for Neighbours {
    async fn latest(&self, request: &str) -> Result<Option<Answer>, String> {
        let found = self.space.find_request(request, split_key);
        let found = found.map_err(|error| error.to_string())?;
        let id = found.as_deref().unwrap_or(request);
        Ok(lock(&self.shared.latest).get(id).cloned())
    }

    async fn send(&self, request: &str, errand: Errand) -> Result<Arc<ItemReport>, String> {
        let found = self.space.find_request(request, split_key);
        let Some(id) = found.map_err(|error| error.to_string())? else {
            // Authorization refers to the request by ID, which tells the user nothing.
            return Err(match errand.for_token {
                true => "this request is no longer in the workspace".into(),
                false => format!(
                    "no request named \"{}\" in this workspace",
                    plain_name(request)
                ),
            });
        };
        if errand.waiting.contains(&id) {
            return Err(
                "these requests need each other's response, so none of them can be sent first"
                    .into(),
            );
        }
        let lineage = self.space.lineage(&id);
        let (Some(own), Some(top)) = (lineage.first(), lineage.last()) else {
            return Err("this request is no longer in the workspace".into());
        };
        let tree = self
            .space
            .tree(&top.id)
            .map_err(|error| error.to_string())?;
        let collection = workspace::with_local_values(&self.space, &tree)
            .map_err(|error| format!("{error:#}"))?;
        unreviewed::refuse(&self.space, &collection, std::slice::from_ref(&id))
            .map_err(|error| format!("{error:#}"))?;
        let shared = &self.shared;
        if let Some(screen) = &shared.screen {
            screen.along(own.doc.name());
        }
        shared.masks.learn_collection(&collection);
        let (environment, globals) = lock(&self.variables).clone();
        let options = RunOptions {
            environment,
            globals,
            selection: Selection::Only(vec![id]),
            limits: shared.limits,
            settings: shared.settings.clone(),
            ignore_saved_proxy: shared.ignore_saved_proxy,
            answers: shared.answers.clone(),
            vault: Some(shared.vault.clone()),
            datasets: Some(shared.datasets.clone()),
            names: shared.names.clone(),
            saved_requests: Some(Arc::new(self.clone())),
            errand,
            ..RunOptions::default()
        };
        let finished = Arc::new(Finished::default());
        let listeners: Vec<Arc<dyn Listener>> = vec![
            Arc::new(shared.masks.clone()),
            shared.clone(),
            finished.clone(),
        ];
        let listener = Arc::new(Everyone(listeners));
        let outcome = shared.runner.run(&collection, options, listener).await;
        let outcome = outcome.map_err(|error| error.to_string())?;
        *lock(&self.variables) = (outcome.scopes.environment, outcome.scopes.globals);
        let report = lock(&finished.0).take();
        report.ok_or_else(|| "the request ran but produced no result".into())
    }
}

/// Keeps the result of a request sent along.
#[derive(Default)]
struct Finished(Mutex<Option<Arc<ItemReport>>>);

impl Listener for Finished {
    fn on(&self, event: &Event) {
        if let Event::ItemFinished(report) = event {
            *lock(&self.0) = Some(report.clone());
        }
    }
}

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}
