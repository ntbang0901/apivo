//! The latest response of each request, for `{{$response('Sign in', '$.token')}}`.

use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex},
    time::SystemTime,
};

use async_trait::async_trait;
use s1post_cookies::Jar;
use s1post_core::Exchange;
use s1post_runner::{
    Answer, Errand, Event, ItemReport, SavedRequests, Source, plain_name, split_key,
};

use crate::{
    ctx::Ctx,
    domain::{asks::Replies, history},
    space::lock,
};

/// Requests remembered, and their total body size. Older ones are read from history.
const KEEP: usize = 200;
const BUDGET: usize = 128 << 20;

struct Kept {
    item: String,
    /// A test server's token must not be sent to the real server.
    environment: Option<String>,
    at: SystemTime,
    exchange: Arc<Exchange>,
}

impl Kept {
    fn is(&self, item: &str, environment: Option<&str>) -> bool {
        self.item == item && self.environment.as_deref() == environment
    }

    fn size(&self) -> usize {
        self.exchange.response().body.len()
    }
}

/// Responses received while the app is open, including requests sent on behalf that skip history.
#[derive(Default)]
pub(crate) struct Latest(Mutex<VecDeque<Kept>>);

impl Latest {
    /// A login step's or `pm.sendRequest`'s response is no request's response.
    pub fn hear(&self, event: &Event, environment: Option<&str>) {
        if let Event::Traffic {
            source: Source::Request | Source::Nested,
            item,
            result: Ok(exchange),
        } = event
        {
            self.put(&item.id, environment, exchange);
        }
    }

    fn put(&self, item: &str, environment: Option<&str>, exchange: &Arc<Exchange>) {
        let mut list = lock(&self.0);
        list.retain(|one| !one.is(item, environment));
        list.push_back(Kept {
            item: item.to_owned(),
            environment: environment.map(str::to_owned),
            at: SystemTime::now(),
            exchange: exchange.clone(),
        });
        let mut bytes: usize = list.iter().map(Kept::size).sum();
        while list.len() > KEEP || (bytes > BUDGET && list.len() > 1) {
            bytes -= list.pop_front().map_or(0, |one| one.size());
        }
    }

    fn get(&self, item: &str, environment: Option<&str>) -> Option<Answer> {
        let list = lock(&self.0);
        let found = list.iter().find(|one| one.is(item, environment))?;
        Some(Answer::of(found.at, &found.exchange))
    }
}

/// Every request of the workspace, other collections included.
#[derive(Clone)]
pub(crate) struct Everywhere {
    pub(super) ctx: Ctx,
    pub(super) environment: Option<String>,
    pub answers: HashMap<String, String>,
    pub(super) replies: Replies,
    /// The run's own cookie jar. `None` means the app's shared one.
    pub jar: Option<Arc<Jar>>,
    /// Keeps variables set by scripts of requests sent on behalf.
    pub keeps_variables: bool,
}

impl std::fmt::Debug for Everywhere {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Everywhere").finish_non_exhaustive()
    }
}

impl Everywhere {
    /// `answers` and `replies` are what the user already answered for the waiting request, since
    /// each is asked once.
    pub fn new(
        ctx: &Ctx,
        environment: Option<String>,
        answers: HashMap<String, String>,
        replies: Replies,
    ) -> Self {
        Self {
            ctx: ctx.clone(),
            environment,
            answers,
            replies,
            jar: None,
            keeps_variables: true,
        }
    }

    async fn find(&self, key: &str) -> Result<Option<String>, String> {
        let key = key.to_owned();
        let found = self
            .ctx
            .files(move |files| files.find_request(&key, split_key))
            .await;
        found.map_err(|error| error.message)
    }
}

#[async_trait]
impl SavedRequests for Everywhere {
    async fn latest(&self, request: &str) -> Result<Option<Answer>, String> {
        let space = self.ctx.space().map_err(|error| error.message)?;
        let environment = self.environment.as_deref();
        // An unsaved request is not in the tree, but its response is still remembered by ID.
        if let Some(answer) = space.latest.get(request, environment) {
            return Ok(Some(answer));
        }
        let id = self.find(request).await?;
        let id = id.as_deref().unwrap_or(request);
        if let Some(answer) = space.latest.get(id, environment) {
            return Ok(Some(answer));
        }
        let old = history::latest(&self.ctx, id, self.environment.clone()).await;
        old.map_err(|error| error.message)
    }

    async fn send(&self, request: &str, errand: Errand) -> Result<Arc<ItemReport>, String> {
        let Some(id) = self.find(request).await? else {
            // The auth part refers to requests by ID, which users cannot read.
            return Err(if errand.for_token {
                "this request is no longer in the workspace".into()
            } else {
                let name = plain_name(request);
                format!("no request in this workspace is named \"{name}\"")
            });
        };
        if errand.waiting.contains(&id) {
            return Err(
                "these requests need each other's responses, so none of them can be sent first"
                    .into(),
            );
        }
        self.run(&id, errand).await.map_err(|error| error.message)
    }
}
