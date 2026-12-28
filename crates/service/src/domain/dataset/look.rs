//! File preview, copying into the workspace, and the state of each source of a dataset.

use std::{
    fs,
    io::{self, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
    time::{Duration, Instant, UNIX_EPOCH},
};

use base64::Engine;
use s1post_dataset::{
    Cache, Column, Files, Loaded, Look, SAMPLE_CSV, SAMPLE_FILE, TroubleKind, keep, keep_copy,
    resolve, safe_name,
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

/// An unloaded source smaller than this is loaded when its state is asked.
const SMALL: u64 = 2 * 1024 * 1024;
const TRUSTED: &str = "datasets.trusted";

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("dataset.look", look),
        Route::new("dataset.take", take),
        Route::new("dataset.trust", trust),
        Route::new("dataset.shape", shape),
        Route::new("dataset.broken", broken),
        Route::new("dataset.load", load),
        Route::new("dataset.sample", sample),
        Route::new("dataset.upload", upload),
    ]
}

/// A file outside the workspace that this machine's user let a dataset read.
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
    /// Absolute, or relative to the workspace directory.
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
    /// File name in the workspace, the current one by default.
    name: Option<String>,
}

#[derive(Serialize, TS)]
struct DatasetTaken {
    /// The path to write into the dataset.
    path: String,
}

/// Copies a file into the workspace. A same-named file with other content gets a number appended.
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
        let path = keep_copy(&root, &from, &name).map_err(|error| {
            ApiError::refused(format!("could not copy {}: {error}", from.display()))
        })?;
        Ok(DatasetTaken { path })
    })
    .await?
}

#[derive(Deserialize, TS)]
struct UploadDataFile {
    /// The same ID for every piece of one file.
    id: String,
    name: String,
    #[ts(type = "number")]
    offset: u64,
    /// The content of this piece, as base64.
    data: String,
}

/// A file dropped on the window has no path, so the UI sends its content to be read from a
/// temporary copy.
async fn upload(ctx: Ctx, params: UploadDataFile) -> Result<DatasetTaken, ApiError> {
    let folder = ctx.app.datasets().dropped().join(safe_name(&params.id));
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(&params.data)
        .map_err(|_| ApiError::invalid("the content of the uploaded file is corrupted"))?;
    tokio::task::spawn_blocking(move || {
        let unwritten = |error: io::Error| {
            ApiError::refused(format!("could not write a temporary file: {error}"))
        };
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

#[derive(Deserialize, TS)]
struct TrustDataFile {
    path: String,
}

async fn trust(ctx: Ctx, params: TrustDataFile) -> Result<(), ApiError> {
    let file = resolve(&ctx.space()?.root, &params.path);
    let real = file
        .canonicalize()
        .map_err(|_| ApiError::not_found(format!("cannot find the file {}", params.path)))?;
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
    /// A file outside the workspace that this machine has not allowed reading.
    Untrusted,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct SourceShape {
    id: String,
    status: SourceStatus,
    message: Option<String>,
    columns: Vec<Column>,
    /// `null` when not loaded.
    rows: Option<u32>,
    /// Rows with a mismatched cell count.
    ragged: u32,
    #[ts(type = "number")]
    size: u64,
    /// The file is inside the workspace, so other machines have it too.
    inside: bool,
    /// Full path on this machine.
    file: String,
    /// When loaded, in Unix milliseconds.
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

#[derive(Serialize, TS)]
struct DatasetBroken {
    id: String,
    /// Why the first broken source cannot be read.
    message: String,
}

/// Datasets with a source whose file is missing or unread. Only looks at files without reading
/// them, so the sidebar can ask about every dataset.
async fn broken(ctx: Ctx, _: Nothing) -> Result<Vec<DatasetBroken>, ApiError> {
    let datasets = ctx
        .files(|files| {
            let entries = files.datasets().iter().filter_map(|id| files.get(id).ok());
            Ok(entries
                .filter(|entry| entry.problem.is_none())
                .filter_map(|entry| match entry.doc.as_ref() {
                    Doc::Dataset(doc) => Some((entry.id.clone(), doc.sources.clone())),
                    _ => None,
                })
                .collect::<Vec<_>>())
        })
        .await?;
    let trusted = ctx.trusted_files()?;
    let root = ctx.space()?.root.clone();
    tokio::task::spawn_blocking(move || {
        let outside = |real: &Path| trusted.allows(real);
        let files = Files {
            root: &root,
            outside: &outside,
        };
        let first = |sources: &[SourceDoc]| {
            sources
                .iter()
                .find_map(|source| files.open(&source.path).err())
        };
        datasets
            .into_iter()
            .filter_map(|(id, sources)| {
                first(&sources).map(|trouble| DatasetBroken {
                    id,
                    message: trouble.message,
                })
            })
            .collect()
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
    /// Reads the file again even with a cache.
    fresh: Option<bool>,
    job: String,
}

async fn load(ctx: Ctx, params: LoadDatasetSource) -> Result<SourceShape, ApiError> {
    let doc = ctx.dataset(&params.id, params.doc).await?;
    let source = doc
        .source(&params.source)
        .cloned()
        .ok_or_else(|| ApiError::not_found("the dataset no longer has this source"))?;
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

/// A sample dataset of 100 customers, to try without any file.
async fn sample(ctx: Ctx, _: Nothing) -> Result<DatasetSampled, ApiError> {
    let root = ctx.space()?.root.clone();
    let path = keep(&root, SAMPLE_FILE, |target| {
        // Only writes a new file, so an existing link cannot lead outside the workspace.
        match fs::File::create_new(target) {
            Ok(mut file) => file.write_all(SAMPLE_CSV.as_bytes()).map(|()| true),
            Err(error) if error.kind() != io::ErrorKind::AlreadyExists => Err(error),
            Err(_) => Ok(fs::read(target).is_ok_and(|text| text == SAMPLE_CSV.as_bytes())),
        }
    })
    .map_err(|error| ApiError::refused(format!("could not write the sample file: {error}")))?;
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
                    1 => "Sample customers".to_owned(),
                    _ => format!("Sample customers {number}"),
                })
                .find(|name| !taken.contains(&name.as_str()))
                .unwrap_or_default();
            let doc = DatasetDoc {
                name,
                sources: vec![SourceDoc {
                    id: new_id(),
                    name: "customers".into(),
                    path,
                    ..SourceDoc::default()
                }],
                views: vec![ViewDoc {
                    id: new_id(),
                    name: "London customers".into(),
                    query: "SELECT * FROM customers\nWHERE city = 'London'\nORDER BY score DESC"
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
