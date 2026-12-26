//! Response mới nhất của mỗi request, cho `{{$response('Đăng nhập', '$.token')}}`.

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
use s1post_store::{Doc, StoreError, Workspace};

use crate::{
    ctx::Ctx,
    domain::{history, vault::VaultReplies},
    space::lock,
};

/// Số request được nhớ, và tổng dung lượng body của chúng. Cũ hơn thì đọc lại từ lịch sử.
const KEEP: usize = 200;
const BUDGET: usize = 128 << 20;

struct Kept {
    item: String,
    /// Token của server thử không được đem gửi sang server thật.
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

/// Những response vừa nhận trong lúc app đang mở, kể cả của request được gửi kèm và không vào lịch sử.
#[derive(Default)]
pub(crate) struct Latest(Mutex<VecDeque<Kept>>);

impl Latest {
    /// Response của bước đăng nhập hay của `pm.sendRequest` không phải response của request nào.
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

/// Mọi request của workspace, kể cả những request ở collection khác.
#[derive(Clone)]
pub(crate) struct Everywhere {
    pub(super) ctx: Ctx,
    pub(super) environment: Option<String>,
    pub answers: HashMap<String, String>,
    pub(super) vault: VaultReplies,
    /// Kho cookie riêng của lần chạy. `None` là kho chung của app.
    pub jar: Option<Arc<Jar>>,
    /// Giữ lại những biến mà script của request được gửi kèm đã đặt.
    pub keeps_variables: bool,
}

impl std::fmt::Debug for Everywhere {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Everywhere").finish_non_exhaustive()
    }
}

impl Everywhere {
    /// `answers` và `vault` là những gì người dùng đã trả lời cho request đang chờ, vì mỗi câu chỉ hỏi
    /// một lần.
    pub fn new(
        ctx: &Ctx,
        environment: Option<String>,
        answers: HashMap<String, String>,
        vault: VaultReplies,
    ) -> Self {
        Self {
            ctx: ctx.clone(),
            environment,
            answers,
            vault,
            jar: None,
            keeps_variables: true,
        }
    }

    async fn find(&self, key: &str) -> Result<Option<String>, String> {
        let key = key.to_owned();
        let found = self.ctx.files(move |files| find(files, &key)).await;
        found.map_err(|error| error.message)
    }
}

#[async_trait]
impl SavedRequests for Everywhere {
    async fn latest(&self, request: &str) -> Result<Option<Answer>, String> {
        let space = self.ctx.space().map_err(|error| error.message)?;
        let environment = self.environment.as_deref();
        // Request chưa lưu không có trong cây, nhưng response của nó vẫn được nhớ theo ID.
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
            // Phần xác thực chỉ tới request bằng ID, mà ID thì người dùng không đọc ra gì.
            return Err(if errand.for_token {
                "request này không còn trong workspace".into()
            } else {
                let name = plain_name(request);
                format!("không có request nào tên \"{name}\" trong workspace này")
            });
        };
        if errand.waiting.contains(&id) {
            return Err(
                "các request này cần response của nhau, nên không request nào gửi được trước"
                    .into(),
            );
        }
        self.run(&id, errand).await.map_err(|error| error.message)
    }
}

/// ID thắng, rồi tới phần đầu của ID mà bộ chọn ghi sau tên, rồi mới tới tên.
fn find(files: &Workspace, key: &str) -> Result<Option<String>, StoreError> {
    if files.get(key).is_ok() {
        return Ok(Some(key.to_owned()));
    }
    let (name, prefix) = split_key(key).map_or((key, None), |(name, id)| (name, Some(id)));
    let mut by_id = vec![];
    let mut by_name = vec![];
    let mut waiting = files.collections().to_vec();
    while let Some(id) = waiting.pop() {
        let entry = files.get(&id)?;
        waiting.extend(entry.children.iter().cloned());
        let Doc::Request(doc) = entry.doc.as_ref() else {
            continue;
        };
        if prefix.is_some_and(|prefix| id.starts_with(prefix)) {
            by_id.push(id.clone());
        }
        if doc.name == name {
            by_name.push(id);
        }
    }
    for found in [by_id, by_name] {
        match found.as_slice() {
            [] => {}
            [only] => return Ok(Some(only.clone())),
            _ => {
                return Err(StoreError::Refused(format!(
                    "có nhiều request tên \"{name}\". Chọn lại bằng bộ chọn response để chỉ đúng một request"
                )));
            }
        }
    }
    Ok(None)
}
