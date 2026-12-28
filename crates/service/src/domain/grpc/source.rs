//! Định nghĩa lấy từ file `.proto`, `.protoset` và link, biên dịch lại khi file đổi.

use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, LazyLock, Mutex},
};

use openssl::sha::sha256;
use s1post_grpc::{Problem, Schema};
use s1post_store::GrpcDefinition;

use super::{
    disk::{Disk, Stamps, compile, unchanged},
    link::download,
};
use crate::{ApiError, ctx::Ctx, space::lock};

/// Nhiều hơn thế này là chọn nhầm thư mục.
pub(super) const MOST_FILES: usize = 2000;
const REMEMBERED: usize = 32;

#[derive(Default)]
pub(super) struct Loaded {
    pub schema: Option<Arc<Schema>>,
    pub problems: Vec<Problem>,
    /// Các file định nghĩa sau khi mở thư mục ra.
    pub files: Vec<String>,
}

impl Loaded {
    /// Câu nói vì sao không có định nghĩa.
    pub fn why_not(&self) -> String {
        self.problems.first().map_or_else(
            || "could not read the definition".to_owned(),
            |problem| match problem.line {
                Some(line) => format!("{} line {line}: {}", problem.file, problem.text),
                None if problem.file.is_empty() => problem.text.clone(),
                None => format!("{}: {}", problem.file, problem.text),
            },
        )
    }
}

/// Bản đã biên dịch, theo thư mục workspace và định nghĩa.
static COMPILED: LazyLock<Mutex<Compiled>> = LazyLock::new(Mutex::default);
/// Định nghĩa giao diện đang xem, theo khóa đã đưa cho nó.
static SHOWN: LazyLock<Mutex<Shown>> = LazyLock::new(Mutex::default);

type Compiled = HashMap<String, (Stamps, Arc<Loaded>)>;
type Shown = VecDeque<(String, Arc<Schema>)>;

/// Trả về khóa để `grpc.shape` và `grpc.sample` hỏi lại đúng định nghĩa này.
pub(super) fn show(schema: &Arc<Schema>) -> String {
    let digest = sha256(&schema.to_set());
    let key: String = digest[..16]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let mut shown = lock(&SHOWN);
    shown.retain(|(other, _)| *other != key);
    shown.push_back((key.clone(), schema.clone()));
    if shown.len() > REMEMBERED {
        shown.pop_front();
    }
    key
}

pub(super) fn shown(key: &str) -> Result<Arc<Schema>, ApiError> {
    let shown = lock(&SHOWN);
    let found = shown.iter().find(|(other, _)| other == key);
    found
        .map(|(_, schema)| schema.clone())
        .ok_or_else(|| ApiError::not_found("this definition is no longer in memory; load it again"))
}

pub(super) fn is_link(path: &str) -> bool {
    path.starts_with("https://") || path.starts_with("http://")
}

pub(super) fn is_set(path: &str) -> bool {
    path.ends_with(".protoset") || path.ends_with(".pb")
}

/// `refresh` tải lại các link thay vì dùng bản đã giữ.
pub(super) async fn load(
    ctx: &Ctx,
    definition: &GrpcDefinition,
    refresh: bool,
) -> Result<Arc<Loaded>, ApiError> {
    let space = ctx.space()?;
    let root = space.root.clone();
    let mut linked = vec![];
    let mut failed = vec![];
    for link in definition.files.iter().filter(|file| is_link(file)) {
        let kept = ctx.db().grpc_schema(&space.id, link)?;
        match kept.filter(|_| !refresh) {
            Some(kept) => linked.extend(kept.descriptor),
            None => match download(ctx, link).await? {
                Ok(set) => {
                    ctx.db().keep_grpc_schema(&space.id, link, &set)?;
                    linked.extend(set);
                }
                Err(reason) => failed.push(Problem::about(link, reason)),
            },
        }
    }
    let key = format!(
        "{}\n{}\n{:x?}",
        root.display(),
        serde_json::to_string(definition).unwrap_or_default(),
        sha256(&linked)
    );
    if failed.is_empty()
        && let Some((stamps, loaded)) = lock(&COMPILED).get(&key)
        && unchanged(stamps)
    {
        return Ok(loaded.clone());
    }
    let definition = definition.clone();
    let compiling = tokio::task::spawn_blocking(move || {
        let disk = Disk {
            root,
            seen: Mutex::default(),
        };
        let mut loaded = compile(&disk, &definition, &linked);
        loaded.problems.extend(failed);
        let stamps = std::mem::take(&mut *lock(&disk.seen));
        (stamps, Arc::new(loaded))
    });
    let (stamps, loaded) = compiling.await?;
    let mut compiled = lock(&COMPILED);
    if compiled.len() >= REMEMBERED {
        compiled.clear();
    }
    compiled.insert(key, (stamps, loaded.clone()));
    Ok(loaded)
}
