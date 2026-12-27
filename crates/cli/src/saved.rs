//! Request ở collection khác của cùng workspace, cho `{{$response(...)}}` và `loginRequest`.

use std::{
    collections::HashMap,
    fmt,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::SystemTime,
};

use async_trait::async_trait;
use s1post_core::Scope;
use s1post_model::Settings;
use s1post_runner::{
    Answer, Errand, Event, ItemReport, Limits, Listener, RunOptions, Runner, SavedRequests,
    Selection, Source, Vault, plain_name, split_key,
};
use s1post_store::{Workspace, collection_to_model};

use crate::{
    args::NetworkArgs, load, masks::Masks, network, report::terminal::Terminal, setup::Everyone,
};

/// Dùng chung cho cả lệnh, qua mọi collection sẽ chạy.
pub struct Shared {
    pub runner: Arc<Runner>,
    pub masks: Masks,
    pub screen: Option<Arc<Terminal>>,
    pub vault: Arc<dyn Vault>,
    pub answers: HashMap<String, String>,
    pub limits: Limits,
    pub settings: Settings,
    pub ignore_saved_proxy: bool,
    /// Response mới nhất của mỗi request đã gửi, theo ID, để khỏi đăng nhập lại ở collection sau.
    latest: Mutex<HashMap<String, Answer>>,
}

impl Shared {
    pub fn new(
        runner: Arc<Runner>,
        masks: Masks,
        screen: Option<Arc<Terminal>>,
        vault: Arc<dyn Vault>,
        answers: HashMap<String, String>,
        network: &NetworkArgs,
    ) -> Arc<Self> {
        Arc::new(Self {
            runner,
            masks,
            screen,
            vault,
            answers,
            limits: network::limits(network, None),
            settings: network::settings(network),
            ignore_saved_proxy: network::picks_proxy(network),
            latest: Mutex::default(),
        })
    }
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

/// Environment và globals mà các request gửi kèm thấy và có thể đổi.
type Variables = Arc<Mutex<(Scope, Scope)>>;

/// Một collection đang chạy, nhìn ra cả workspace của nó.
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

    /// Giữ lại cho collection sau những biến mà request gửi kèm đã đặt, trừ biến chính lần chạy đã đổi.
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
            // Phần xác thực chỉ tới request bằng ID, mà ID thì người dùng không đọc ra gì.
            return Err(match errand.for_token {
                true => "request này không còn trong workspace".into(),
                false => format!(
                    "không có request nào tên \"{}\" trong workspace này",
                    plain_name(request)
                ),
            });
        };
        if errand.waiting.contains(&id) {
            return Err(
                "các request này cần response của nhau, nên không request nào gửi được trước"
                    .into(),
            );
        }
        let lineage = self.space.lineage(&id);
        let (Some(own), Some(top)) = (lineage.first(), lineage.last()) else {
            return Err("request này không còn trong workspace".into());
        };
        let tree = self
            .space
            .tree(&top.id)
            .map_err(|error| error.to_string())?;
        let collection = collection_to_model(&tree);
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
        report.ok_or_else(|| "request chạy xong mà không có kết quả".into())
    }
}

/// Giữ lại kết quả của request gửi kèm.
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
