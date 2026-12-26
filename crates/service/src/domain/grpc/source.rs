//! Định nghĩa lấy từ file `.proto`, `.protoset` và link, biên dịch lại khi file đổi.

use std::{
    collections::{HashMap, VecDeque},
    fs,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, Mutex},
    time::SystemTime,
};

use openssl::sha::sha256;
use s1post_grpc::{Problem, Schema, Sources};
use s1post_store::GrpcDefinition;

use crate::{ApiError, ctx::Ctx, domain::import::web::Downloader, space::lock};

/// Nhiều hơn thế này là chọn nhầm thư mục.
const MOST_FILES: usize = 2000;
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
            || "không đọc được định nghĩa".to_owned(),
            |problem| match problem.line {
                Some(line) => format!("{} dòng {line}: {}", problem.file, problem.text),
                None => format!("{} {}", problem.file, problem.text)
                    .trim()
                    .to_owned(),
            },
        )
    }
}

type Stamps = Vec<(PathBuf, Option<(SystemTime, u64)>)>;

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
        .ok_or_else(|| ApiError::not_found("định nghĩa này không còn trong bộ nhớ, hãy tải lại"))
}

fn is_link(path: &str) -> bool {
    path.starts_with("https://") || path.starts_with("http://")
}

fn is_set(path: &str) -> bool {
    path.ends_with(".protoset") || path.ends_with(".pb")
}

/// Đọc file định nghĩa và nhớ lúc đọc chúng ra sao.
struct Disk {
    root: PathBuf,
    seen: Mutex<Stamps>,
}

impl Disk {
    fn path(&self, path: &str) -> PathBuf {
        self.root.join(path)
    }

    fn watch(&self, path: &Path) {
        let stamp = fs::metadata(path)
            .ok()
            .and_then(|found| Some((found.modified().ok()?, found.len())));
        lock(&self.seen).push((path.to_owned(), stamp));
    }
}

impl Sources for Disk {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        // Định nghĩa đến từ collection của người khác được, nên không đọc file loại khác.
        if !path.ends_with(".proto") && !is_set(path) {
            return None;
        }
        let path = self.path(path);
        self.watch(&path);
        fs::read(path).ok()
    }
}

fn unchanged(stamps: &Stamps) -> bool {
    stamps.iter().all(|(path, stamp)| {
        let now = fs::metadata(path)
            .ok()
            .and_then(|found| Some((found.modified().ok()?, found.len())));
        now == *stamp
    })
}

/// Mở thư mục thành các file `.proto` bên trong.
fn expand(disk: &Disk, files: &[String], problems: &mut Vec<Problem>) -> Vec<String> {
    let mut found = vec![];
    for file in files.iter().filter(|file| !is_link(file)) {
        let file = file.trim_end_matches('/');
        if !disk.path(file).is_dir() {
            found.push(file.to_owned());
            continue;
        }
        let mut folders = vec![file.to_owned()];
        while let Some(folder) = folders.pop() {
            let path = disk.path(&folder);
            disk.watch(&path);
            let entries = fs::read_dir(path).into_iter().flatten().flatten();
            for entry in entries {
                let Ok(name) = entry.file_name().into_string() else {
                    continue;
                };
                let child = format!("{folder}/{name}");
                if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    folders.push(child);
                } else if name.ends_with(".proto") {
                    found.push(child);
                }
            }
            if found.len() + folders.len() > MOST_FILES {
                problems.push(Problem::about(
                    file,
                    format!("thư mục có hơn {MOST_FILES} mục, hãy chọn thư mục hẹp hơn"),
                ));
                return found;
            }
        }
    }
    found.sort();
    found.dedup();
    found
}

/// Ghép các `FileDescriptorSet`: nối byte lại là gộp danh sách file.
fn compile(disk: &Disk, definition: &GrpcDefinition, linked: &[u8]) -> Loaded {
    let mut problems = vec![];
    let files = expand(disk, &definition.files, &mut problems);
    let (sets, protos): (Vec<String>, Vec<String>) =
        files.iter().cloned().partition(|file| is_set(file));
    let mut schema = if protos.is_empty() {
        None
    } else {
        match Schema::compile(disk, &protos, &definition.import_paths) {
            Ok(schema) => Some(schema),
            Err(found) => {
                problems.extend(found);
                None
            }
        }
    };
    if !sets.is_empty() || !linked.is_empty() {
        let mut all = schema.as_ref().map(Schema::to_set).unwrap_or_default();
        all.extend_from_slice(linked);
        for set in &sets {
            match disk.read(set) {
                Some(data) => all.extend(data),
                None => problems.push(Problem::about(set, "không đọc được file này")),
            }
        }
        match Schema::from_set(&all) {
            Ok(joined) => schema = Some(joined),
            Err(found) => problems.extend(found),
        }
    }
    if let Some(schema) = &schema {
        problems.extend(schema.unusable().iter().cloned());
    }
    Loaded {
        schema: schema.map(Arc::new),
        problems,
        files,
    }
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

/// Các file tải được từ link, cùng những file chúng import, tính từ chỗ của link.
struct Fetched(HashMap<String, Vec<u8>>);

impl Sources for Fetched {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.0.get(path).cloned()
    }
}

/// Lỗi trong là câu cho người dùng.
async fn download(ctx: &Ctx, link: &str) -> Result<Result<Vec<u8>, String>, ApiError> {
    let downloader = match Downloader::new(ctx)? {
        Ok(downloader) => downloader,
        Err(reason) => return Ok(Err(reason)),
    };
    let (content, at) = match downloader.get(link).await {
        Ok(found) => found,
        Err(reason) => return Ok(Err(reason)),
    };
    let path = at.split(['?', '#']).next().unwrap_or_default();
    if is_set(path) {
        return Ok(Ok(content));
    }
    let (base, name) = path.rsplit_once('/').unwrap_or(("", path));
    let name = if name.ends_with(".proto") {
        name.to_owned()
    } else {
        "link.proto".to_owned()
    };
    let mut fetched = Fetched(HashMap::from([(name.clone(), content)]));
    loop {
        let problems = match Schema::compile(&fetched, std::slice::from_ref(&name), &[]) {
            Ok(schema) => return Ok(Ok(schema.to_set())),
            Err(problems) => problems,
        };
        let missing: Vec<String> = problems
            .iter()
            .filter_map(|problem| problem.missing.clone())
            .filter(|missing| !fetched.0.contains_key(missing))
            .collect();
        if missing.is_empty() || fetched.0.len() > MOST_FILES {
            let first = problems.into_iter().next().unwrap_or_default();
            return Ok(Err(first.text));
        }
        for file in missing {
            match downloader.get(&format!("{base}/{file}")).await {
                Ok((content, _)) => fetched.0.insert(file, content),
                Err(reason) => return Ok(Err(format!("không tải được {file}: {reason}"))),
            };
        }
    }
}
