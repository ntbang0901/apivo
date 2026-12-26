//! Xem trước file, chép vào workspace, và tình trạng từng nguồn của một dataset.

use std::{
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
    time::{Duration, Instant, UNIX_EPOCH},
};

use base64::Engine;
use s1post_dataset::{
    Cache, Column, Files, Loaded, Look, SAMPLE_CSV, SAMPLE_FILE, TroubleKind, resolve,
};
use s1post_local::Db;
use s1post_store::{DatasetDoc, Doc, Place, ReadOptions, SourceDoc, ViewDoc, new_id};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    ApiError, AppEvent,
    ctx::Ctx,
    route::{Nothing, Route},
};

/// Thư mục trong workspace giữ file dữ liệu được chép vào.
const KEPT: &str = "datasets/files";
/// Nguồn chưa nạp mà nhỏ hơn thế thì nạp luôn lúc hỏi tình trạng.
const SMALL: u64 = 2 * 1024 * 1024;
const TRUSTED: &str = "datasets.trusted";

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("dataset.look", look),
        Route::new("dataset.take", take),
        Route::new("dataset.trust", trust),
        Route::new("dataset.shape", shape),
        Route::new("dataset.load", load),
        Route::new("dataset.sample", sample),
        Route::new("dataset.upload", upload),
    ]
}

/// File ngoài workspace mà người dùng máy này đã cho dataset đọc.
#[derive(Clone)]
pub(crate) struct Trusted {
    everything: bool,
    files: Vec<PathBuf>,
}

impl Trusted {
    fn read(db: &Db) -> Result<Vec<PathBuf>, ApiError> {
        let saved = db.state("", TRUSTED)?;
        Ok(saved
            .and_then(|value| serde_json::from_value(value).ok())
            .unwrap_or_default())
    }

    pub fn allows(&self, file: &Path) -> bool {
        self.everything || self.files.iter().any(|known| known == file)
    }
}

impl Ctx {
    pub(crate) fn trusted_files(&self) -> Result<Trusted, ApiError> {
        Ok(Trusted {
            everything: self.app.settings().files.allow_outside,
            files: Trusted::read(self.db())?,
        })
    }
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct LookAtFile {
    /// Tuyệt đối, hoặc tính từ thư mục workspace.
    path: String,
    options: Option<ReadOptions>,
}

async fn look(ctx: Ctx, params: LookAtFile) -> Result<Look, ApiError> {
    let file = resolve(&ctx.space()?.root, &params.path);
    let options = params.options.unwrap_or_default();
    tokio::task::spawn_blocking(move || {
        Ok(s1post_dataset::look(
            &file,
            &options,
            &AtomicBool::new(false),
        )?)
    })
    .await?
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct TakeDataFile {
    path: String,
    /// Tên file trong workspace, mặc định là tên đang có.
    name: Option<String>,
}

#[derive(Serialize, TS)]
struct DatasetTaken {
    /// Đường dẫn để ghi vào dataset.
    path: String,
}

/// Chép file vào workspace. File cùng tên mà khác nội dung thì bản mới thêm số ở cuối.
async fn take(ctx: Ctx, params: TakeDataFile) -> Result<DatasetTaken, ApiError> {
    let root = ctx.space()?.root.clone();
    tokio::task::spawn_blocking(move || {
        let from = resolve(&root, &params.path);
        let given = params.name.filter(|name| !name.trim().is_empty());
        let name = match &given {
            Some(name) => name.clone(),
            None => from
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
        };
        let path = keep(&root, &name, |target| {
            if target.exists() {
                return same(&from, target);
            }
            fs::copy(&from, target).map(|_| true)
        })
        .map_err(|error| {
            ApiError::refused(format!("không chép được {}: {error}", from.display()))
        })?;
        Ok(DatasetTaken { path })
    })
    .await?
}

/// Đặt file vào `datasets/files`. `place` trả về `false` khi tên đó đã thuộc về nội dung khác.
pub(super) fn keep(
    root: &Path,
    name: &str,
    place: impl Fn(&Path) -> io::Result<bool>,
) -> io::Result<String> {
    let name = safe_name(name);
    let (stem, end) = match name.rsplit_once('.') {
        Some((stem, end)) => (stem, format!(".{end}")),
        None => (name.as_str(), String::new()),
    };
    fs::create_dir_all(root.join(KEPT))?;
    let mut number = 1;
    loop {
        let name = match number {
            1 => format!("{stem}{end}"),
            _ => format!("{stem}-{number}{end}"),
        };
        let path = format!("{KEPT}/{name}");
        if place(&root.join(&path))? {
            return Ok(path);
        }
        number += 1;
    }
}

fn same(a: &Path, b: &Path) -> io::Result<bool> {
    if fs::metadata(a)?.len() != fs::metadata(b)?.len() {
        return Ok(false);
    }
    let (mut a, mut b) = (File::open(a)?, File::open(b)?);
    let (mut left, mut right) = (vec![0; 1 << 16], vec![0; 1 << 16]);
    loop {
        let count = a.read(&mut left)?;
        if count == 0 {
            return Ok(true);
        }
        b.read_exact(&mut right[..count])?;
        if left[..count] != right[..count] {
            return Ok(false);
        }
    }
}

#[derive(Deserialize, TS)]
struct UploadDataFile {
    /// Cùng ID cho mọi mẩu của một file.
    id: String,
    name: String,
    #[ts(type = "number")]
    offset: u64,
    /// Nội dung mẩu này, dạng base64.
    data: String,
}

/// File thả vào cửa sổ không có đường dẫn, nên giao diện gửi nội dung sang để đọc từ bản tạm.
async fn upload(ctx: Ctx, params: UploadDataFile) -> Result<DatasetTaken, ApiError> {
    let folder = ctx.app.datasets().dropped().join(safe_name(&params.id));
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(&params.data)
        .map_err(|_| ApiError::invalid("nội dung file gửi sang bị hỏng"))?;
    tokio::task::spawn_blocking(move || {
        let unwritten =
            |error: io::Error| ApiError::refused(format!("không ghi được file tạm: {error}"));
        fs::create_dir_all(&folder).map_err(unwritten)?;
        let path = folder.join(safe_name(&params.name));
        let mut file = fs::OpenOptions::new()
            .create(true)
            .truncate(params.offset == 0)
            .write(true)
            .open(&path)
            .map_err(unwritten)?;
        file.seek(SeekFrom::Start(params.offset))
            .map_err(unwritten)?;
        file.write_all(&bytes).map_err(unwritten)?;
        Ok(DatasetTaken {
            path: path.display().to_string(),
        })
    })
    .await?
}

/// Một tên file trơn, không dẫn được ra khỏi thư mục chứa nó.
fn safe_name(name: &str) -> String {
    let name = name.replace(['/', '\\'], "-");
    let name = name.trim_start_matches('.');
    let name = if name.is_empty() { "du-lieu.csv" } else { name };
    name.to_owned()
}

#[derive(Deserialize, TS)]
struct TrustDataFile {
    path: String,
}

async fn trust(ctx: Ctx, params: TrustDataFile) -> Result<(), ApiError> {
    let file = resolve(&ctx.space()?.root, &params.path);
    let real = file
        .canonicalize()
        .map_err(|_| ApiError::not_found(format!("không thấy file {}", params.path)))?;
    let mut known = Trusted::read(ctx.db())?;
    if !known.contains(&real) {
        known.push(real);
        ctx.db()
            .set_state("", TRUSTED, Some(&serde_json::to_value(known)?))?;
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
enum SourceStatus {
    Ready,
    NotLoaded,
    Missing,
    Broken,
    /// File ngoài workspace mà máy này chưa cho đọc.
    Untrusted,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct SourceShape {
    id: String,
    status: SourceStatus,
    message: Option<String>,
    columns: Vec<Column>,
    /// `null` khi chưa nạp.
    rows: Option<u32>,
    /// Số dòng lệch ô.
    ragged: u32,
    #[ts(type = "number")]
    size: u64,
    /// File nằm trong workspace, nên máy khác cũng có.
    inside: bool,
    /// Đường dẫn đầy đủ trên máy này.
    file: String,
    /// Lúc nạp, tính bằng mili giây từ 1970.
    loaded_at: Option<f64>,
}

impl SourceShape {
    fn loaded(&mut self, loaded: Loaded) {
        self.status = SourceStatus::Ready;
        self.columns = loaded.columns;
        self.rows = Some(u32::try_from(loaded.rows).unwrap_or(u32::MAX));
        self.ragged = u32::try_from(loaded.ragged).unwrap_or(u32::MAX);
        let since = loaded.loaded_at.duration_since(UNIX_EPOCH).ok();
        self.loaded_at = since.map(|time| time.as_secs_f64() * 1000.0);
    }
}

fn shape_of(cache: &Cache, root: &Path, trusted: &Trusted, source: &SourceDoc) -> SourceShape {
    let file = resolve(root, &source.path);
    let real = file.canonicalize().ok();
    let inside = match (&real, root.canonicalize()) {
        (Some(real), Ok(root)) => real.starts_with(root),
        _ => file.starts_with(root),
    };
    let mut shape = SourceShape {
        id: source.id.clone(),
        status: SourceStatus::NotLoaded,
        message: None,
        columns: vec![],
        rows: None,
        ragged: 0,
        size: fs::metadata(&file)
            .map(|meta| meta.len())
            .unwrap_or_default(),
        inside,
        file: file.display().to_string(),
        loaded_at: None,
    };
    let outside = |real: &Path| trusted.allows(real);
    let files = Files {
        root,
        outside: &outside,
    };
    let stop = AtomicBool::new(false);
    let checked = files.open(&source.path).and_then(|file| {
        if let Some(loaded) = cache.cached(&file, &source.read) {
            return Ok(Some(loaded));
        }
        if shape.size <= SMALL {
            return cache
                .load(&file, &source.read, &stop, &mut |_, _| {})
                .map(Some);
        }
        shape.columns = s1post_dataset::look(&file, &source.read, &stop)?.columns;
        Ok(None)
    });
    match checked {
        Ok(Some(loaded)) => shape.loaded(loaded),
        Ok(None) => {}
        Err(trouble) => {
            shape.status = match trouble.kind {
                TroubleKind::Missing => SourceStatus::Missing,
                TroubleKind::Refused => SourceStatus::Untrusted,
                _ => SourceStatus::Broken,
            };
            shape.message = Some(trouble.message);
        }
    }
    shape
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct ReadDatasetShape {
    id: String,
    doc: Option<DatasetDoc>,
}

#[derive(Serialize, TS)]
struct DatasetShape {
    sources: Vec<SourceShape>,
}

async fn shape(ctx: Ctx, params: ReadDatasetShape) -> Result<DatasetShape, ApiError> {
    let doc = ctx.dataset(&params.id, params.doc).await?;
    let (cache, trusted) = (ctx.dataset_cache(), ctx.trusted_files()?);
    let root = ctx.space()?.root.clone();
    tokio::task::spawn_blocking(move || DatasetShape {
        sources: doc
            .sources
            .iter()
            .map(|source| shape_of(&cache, &root, &trusted, source))
            .collect(),
    })
    .await
    .map_err(ApiError::from)
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct LoadDatasetSource {
    id: String,
    doc: Option<DatasetDoc>,
    source: String,
    /// Đọc lại file dù đã có bản đệm.
    fresh: Option<bool>,
    job: String,
}

async fn load(ctx: Ctx, params: LoadDatasetSource) -> Result<SourceShape, ApiError> {
    let doc = ctx.dataset(&params.id, params.doc).await?;
    let source = doc
        .source(&params.source)
        .cloned()
        .ok_or_else(|| ApiError::not_found("dataset không còn nguồn này"))?;
    let (cache, trusted) = (ctx.dataset_cache(), ctx.trusted_files()?);
    let root = ctx.space()?.root.clone();
    let stop = ctx.app.datasets().begin(&params.job);
    let job = params.job.clone();
    let own = ctx.clone();
    let done = tokio::task::spawn_blocking(move || {
        let outside = |real: &Path| trusted.allows(real);
        let file = Files {
            root: &root,
            outside: &outside,
        }
        .open(&source.path)?;
        if params.fresh.unwrap_or_default() {
            cache.forget(&file, &source.read);
        }
        let mut told = Instant::now();
        cache.load(&file, &source.read, &stop, &mut |done, total| {
            if told.elapsed() >= Duration::from_millis(100) {
                told = Instant::now();
                own.emit(AppEvent::DataProgress {
                    job: job.clone(),
                    source: source.name.clone(),
                    done: done as f64,
                    total: total as f64,
                });
            }
        })?;
        Ok::<_, ApiError>(shape_of(&cache, &root, &trusted, &source))
    })
    .await;
    ctx.app.datasets().finish(&params.job);
    let shape = done??;
    ctx.emit(AppEvent::DataReady {
        dataset: params.id,
        source: shape.id.clone(),
    });
    Ok(shape)
}

#[derive(Serialize, TS)]
struct DatasetSampled {
    id: String,
}

/// Dataset mẫu 100 khách, để thử ngay mà chưa cần file nào.
async fn sample(ctx: Ctx, _: Nothing) -> Result<DatasetSampled, ApiError> {
    let root = ctx.space()?.root.clone();
    let path = keep(&root, SAMPLE_FILE, |target| {
        if target.exists() {
            return Ok(fs::read(target)? == SAMPLE_CSV.as_bytes());
        }
        fs::write(target, SAMPLE_CSV).map(|()| true)
    })
    .map_err(|error| ApiError::refused(format!("không ghi được file mẫu: {error}")))?;
    let id = ctx
        .files(move |files| {
            let taken: Vec<&str> = files
                .datasets()
                .iter()
                .filter_map(|id| files.get(id).ok())
                .map(|entry| entry.doc.name())
                .collect();
            let name = (1..)
                .map(|number| match number {
                    1 => "Khách mẫu".to_owned(),
                    _ => format!("Khách mẫu {number}"),
                })
                .find(|name| !taken.contains(&name.as_str()))
                .unwrap_or_default();
            let doc = DatasetDoc {
                name,
                sources: vec![SourceDoc {
                    id: new_id(),
                    name: "khach".into(),
                    path,
                    ..SourceDoc::default()
                }],
                views: vec![ViewDoc {
                    id: new_id(),
                    name: "khách Hà Nội".into(),
                    query: "SELECT * FROM khach\nWHERE thanh_pho = 'Hà Nội'\nORDER BY diem DESC"
                        .into(),
                    ..ViewDoc::default()
                }],
                ..DatasetDoc::default()
            };
            files.add(Doc::Dataset(Box::new(doc)), &Place::default())
        })
        .await?;
    Ok(DatasetSampled { id })
}
