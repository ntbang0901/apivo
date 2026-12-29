//! Every file source becomes a SQLite cache file. Its key covers the path, modified time, size and read
//! options, so a changed file changes the key: a stale copy is never queried.

use std::{
    fs::{self, File, TryLockError},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use rusqlite::{Connection, params_from_iter};
use s1post_store::{ColumnKind, ReadOptions};

use crate::{
    Cell, Column, Sink, Trouble, TroubleKind,
    kinds::{self, Seen},
    read::{self, FileKind, Watch},
    sql::quote_name,
};

/// Bump when the way the cache is built changes.
const VERSION: u32 = 4;
const BATCH: u64 = 50_000;

/// Bytes read and the size of the file.
pub type Progress<'a> = &'a mut dyn FnMut(u64, u64);

#[derive(Clone, Debug)]
pub struct Cache {
    dir: PathBuf,
    /// Total size of the caches kept, in bytes.
    limit: u64,
}

#[derive(Clone, Debug)]
pub struct Loaded {
    pub db: PathBuf,
    pub columns: Vec<Column>,
    pub rows: u64,
    pub ragged: u64,
    pub loaded_at: SystemTime,
}

/// A path written in a dataset file: relative to the workspace folder unless it is already absolute.
pub fn resolve(root: &Path, path: &str) -> PathBuf {
    let path = Path::new(path);
    if path.is_absolute() {
        path.to_owned()
    } else {
        root.join(path)
    }
}

/// Where source files are read from. A dataset may come from someone else's repo, so a file outside the workspace is only
/// read when `outside` agrees: otherwise a script could send a private file of this machine elsewhere.
#[derive(Clone, Copy)]
pub struct Files<'a> {
    pub root: &'a Path,
    pub outside: &'a dyn Fn(&Path) -> bool,
}

impl Files<'_> {
    pub fn open(&self, path: &str) -> Result<PathBuf, Trouble> {
        let file = resolve(self.root, path);
        // The message shows the path as written in the dataset, which is where the user looks for the file.
        let real = fs::canonicalize(&file).map_err(|error| read::failed(Path::new(path), error))?;
        let inside = fs::canonicalize(self.root).is_ok_and(|root| real.starts_with(root));
        if inside || (self.outside)(&real) {
            return Ok(file);
        }
        Err(Trouble::refused(format!(
            "file {path} is outside the workspace and has not been allowed on this machine"
        )))
    }
}

impl Cache {
    pub fn new(dir: impl Into<PathBuf>, limit: u64) -> Self {
        Self {
            dir: dir.into(),
            limit,
        }
    }

    /// The cache of this file, if it has been loaded.
    pub fn cached(&self, file: &Path, options: &ReadOptions) -> Option<Loaded> {
        let key = key(file, options).ok()?;
        open(&self.dir.join(format!("{key}.db")))
    }

    /// Drop the cache so the next query reads the file again.
    pub fn forget(&self, file: &Path, options: &ReadOptions) {
        if let Ok(key) = key(file, options) {
            let _ = fs::remove_file(self.dir.join(format!("{key}.db")));
        }
    }

    pub fn load(
        &self,
        file: &Path,
        options: &ReadOptions,
        stop: &AtomicBool,
        progress: Progress<'_>,
    ) -> Result<Loaded, Trouble> {
        let key = key(file, options)?;
        let target = self.dir.join(format!("{key}.db"));
        if let Some(loaded) = open(&target) {
            touch(&target);
            return Ok(loaded);
        }
        private_dir(&self.dir)?;
        let mut watch = Watch { stop, progress };
        // When two callers load the same key, the second waits and uses what the first just built.
        let lock = File::create(self.dir.join(format!("{key}.lock"))).map_err(Trouble::other)?;
        while let Err(TryLockError::WouldBlock) = lock.try_lock() {
            watch.check()?;
            thread::sleep(Duration::from_millis(20));
        }
        if let Some(loaded) = open(&target) {
            return Ok(loaded);
        }
        let size = fs::metadata(file)
            .map_err(|error| read::failed(file, error))?
            .len();
        self.make_room(size.saturating_mul(2))?;
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let draft = self.dir.join(format!(
            "{key}.{}-{}.tmp",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        let built = build(&draft, file, options, &mut watch)
            .and_then(|()| fs::rename(&draft, &target).map_err(Trouble::other));
        if let Err(trouble) = built {
            let _ = fs::remove_file(&draft);
            return Err(trouble);
        }
        open(&target).ok_or_else(|| Trouble::other("could not open the cache that was just built"))
    }

    /// What a killed load left behind. If someone still holds its lock, it is being loaded.
    fn sweep(&self) {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return;
        };
        for path in entries.flatten().map(|entry| entry.path()) {
            if path.extension().is_none_or(|end| end != "tmp") {
                continue;
            }
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let key = name.split('.').next().unwrap_or_default();
            let lock = File::create(self.dir.join(format!("{key}.lock")));
            if lock.is_ok_and(|lock| lock.try_lock().is_ok()) {
                let _ = fs::remove_file(&path);
            }
        }
    }

    fn make_room(&self, wanted: u64) -> Result<(), Trouble> {
        self.sweep();
        #[cfg(unix)]
        if let Ok(disk) = rustix::fs::statvfs(&self.dir) {
            let free = disk.f_bavail.saturating_mul(disk.f_frsize);
            if free < wanted {
                return Err(Trouble::new(
                    TroubleKind::TooBig,
                    format!(
                        "the disk has {} MB free, loading this file needs about {} MB",
                        free >> 20,
                        (wanted >> 20).max(1)
                    ),
                ));
            }
        }
        let mut kept: Vec<(SystemTime, u64, PathBuf)> = fs::read_dir(&self.dir)
            .map_err(Trouble::other)?
            .filter_map(|entry| {
                let path = entry.ok()?.path();
                let meta = fs::metadata(&path).ok()?;
                let is_cache = path.extension().is_some_and(|end| end == "db");
                is_cache.then(|| (meta.modified().unwrap_or(UNIX_EPOCH), meta.len(), path))
            })
            .collect();
        kept.sort();
        let mut total: u64 = kept.iter().map(|(_, size, _)| size).sum();
        for (_, size, path) in kept {
            if total.saturating_add(wanted) <= self.limit {
                break;
            }
            // A query holding this file open can keep reading it: the OS keeps the content until it is closed.
            if fs::remove_file(path).is_ok() {
                total -= size;
            }
        }
        Ok(())
    }
}

/// The folder and the files in it hold user data, readable by the owner of the machine only.
pub fn private_dir(dir: &Path) -> Result<(), Trouble> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir).map_err(|error| {
        Trouble::file(format!(
            "could not create folder {}: {error}",
            dir.display()
        ))
    })
}

pub(crate) fn private_file(path: &Path) -> Result<(), Trouble> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path).map(drop).map_err(Trouble::other)
}

fn key(file: &Path, options: &ReadOptions) -> Result<String, Trouble> {
    let meta = fs::metadata(file).map_err(|error| read::failed(file, error))?;
    let real = fs::canonicalize(file).map_err(|error| read::failed(file, error))?;
    let changed = meta
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .unwrap_or_default();
    let options = serde_json::to_string(options).map_err(Trouble::other)?;
    let text = format!(
        "{VERSION}\0{}\0{}\0{}\0{options}",
        real.display(),
        changed.as_nanos(),
        meta.len()
    );
    let digest = openssl::sha::sha256(text.as_bytes());
    Ok(digest.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn touch(path: &Path) {
    if let Ok(file) = File::options().write(true).open(path) {
        let _ = file.set_modified(SystemTime::now());
    }
}

fn open(db: &Path) -> Option<Loaded> {
    if !db.is_file() {
        return None;
    }
    let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY;
    let connection = Connection::open_with_flags(db, flags).ok()?;
    let (rows, ragged, loaded_at) = connection
        .query_row("SELECT rows, ragged, loaded FROM meta", [], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })
        .ok()?;
    let mut statement = connection
        .prepare("SELECT name, kind FROM kinds ORDER BY at")
        .ok()?;
    let columns = statement
        .query_map([], |row| {
            Ok(Column {
                name: row.get(0)?,
                kind: row.get(1)?,
            })
        })
        .ok()?
        .collect::<Result<_, _>>()
        .ok()?;
    Some(Loaded {
        db: db.to_owned(),
        columns,
        rows: rows.unsigned_abs(),
        ragged: ragged.unsigned_abs(),
        loaded_at: UNIX_EPOCH + Duration::from_secs(loaded_at.unsigned_abs()),
    })
}

struct Table<'a> {
    connection: &'a Connection,
    options: &'a ReadOptions,
    columns: Vec<Column>,
    /// The forced kind of each column.
    forced: Vec<Option<ColumnKind>>,
    seen: Vec<Seen>,
    /// Cells are CSV text, so their kind has to be guessed.
    written: bool,
    rows: u64,
    /// Number of columns the table has so far.
    made: usize,
    insert: String,
}

impl Table<'_> {
    /// Make the table hold every known column. Adding them one at a time takes seconds for a thousand columns, so the ones known
    /// before the first row are created together.
    fn fit_columns(&mut self) -> Result<(), Trouble> {
        let wanted = self.columns.len();
        if self.made == wanted {
            return Ok(());
        }
        let names: Vec<String> = (0..wanted).map(|at| format!("c{at}")).collect();
        if self.made == 0 {
            let sql = format!("CREATE TABLE raw ({})", names.join(","));
            self.connection.execute(&sql, [])?;
        } else {
            for name in &names[self.made..] {
                let sql = format!("ALTER TABLE raw ADD COLUMN {name}");
                self.connection.execute(&sql, [])?;
            }
        }
        let marks = vec!["?"; wanted].join(",");
        self.insert = format!("INSERT INTO raw ({}) VALUES ({marks})", names.join(","));
        self.made = wanted;
        Ok(())
    }
}

impl Sink for Table<'_> {
    fn column(&mut self, column: Column) -> Result<(), Trouble> {
        let mut seen = Seen::default();
        seen.nested = column.kind == "json";
        self.seen.push(seen);
        let forced = read::forced_on(self.options, &column.name, self.columns.len());
        self.forced.push(forced);
        self.columns.push(column);
        Ok(())
    }

    fn row(&mut self, mut cells: Vec<Cell>) -> Result<bool, Trouble> {
        if self.columns.is_empty() {
            return Ok(true);
        }
        cells.resize(self.columns.len(), Cell::Null);
        for ((cell, seen), forced) in cells.iter_mut().zip(&mut self.seen).zip(&self.forced) {
            match &*cell {
                Cell::Text(text) if self.written => seen.written(text),
                cell => seen.typed(cell),
            }
            if let Some(kind) = forced {
                *cell = kinds::forced(std::mem::replace(cell, Cell::Null), *kind);
            }
        }
        self.fit_columns()?;
        self.connection
            .prepare_cached(&self.insert)?
            .execute(params_from_iter(&cells))?;
        self.rows += 1;
        if self.rows.is_multiple_of(BATCH) {
            self.connection.execute_batch("COMMIT; BEGIN")?;
        }
        Ok(true)
    }
}

fn build(
    draft: &Path,
    file: &Path,
    options: &ReadOptions,
    watch: &mut Watch<'_>,
) -> Result<(), Trouble> {
    private_file(draft)?;
    let connection = Connection::open(draft)?;
    connection.execute_batch(
        "PRAGMA journal_mode=OFF; PRAGMA synchronous=OFF; PRAGMA locking_mode=EXCLUSIVE; \
         PRAGMA cache_size=-65536; BEGIN",
    )?;
    let written = read::kind_of(file)? == FileKind::Csv;
    let mut table = Table {
        connection: &connection,
        options,
        columns: vec![],
        forced: vec![],
        seen: vec![],
        written,
        rows: 0,
        made: 0,
        insert: String::new(),
    };
    let (_, summary) = read::read(file, options, &mut table, watch)?;
    if table.columns.is_empty() {
        table.column(Column {
            name: "column_1".into(),
            kind: String::new(),
        })?;
    }
    table.fit_columns()?;
    finish(&connection, &table, summary.ragged)?;
    Ok(())
}

fn finish(connection: &Connection, table: &Table<'_>, ragged: u64) -> Result<(), Trouble> {
    connection.execute_batch(
        "CREATE TABLE kinds (at INTEGER PRIMARY KEY, name TEXT, kind TEXT); \
         CREATE TABLE meta (rows INTEGER, ragged INTEGER, loaded INTEGER)",
    )?;
    let mut shown = vec![];
    let mut typed = vec![];
    for (at, (column, seen)) in table.columns.iter().zip(&table.seen).enumerate() {
        let chosen = table.forced[at];
        let kind = match chosen {
            Some(ColumnKind::Text) => "text",
            Some(ColumnKind::Number) => "number",
            Some(ColumnKind::Boolean) => "boolean",
            None => seen.kind(),
        };
        let raw = format!("c{at}");
        let value = match (kind, chosen) {
            // A forced column already converted each cell while loading.
            (_, Some(_)) => raw.clone(),
            ("integer", _) if table.written => format!("CAST(NULLIF({raw}, '') AS INTEGER)"),
            ("number", _) if table.written => format!("CAST(NULLIF({raw}, '') AS REAL)"),
            ("boolean", _) => {
                connection.execute(
                    &format!(
                        "UPDATE raw SET {raw} = CASE WHEN {raw} IS NULL OR {raw} = '' THEN NULL \
                         WHEN lower({raw}) IN ('true', '1') THEN 1 ELSE 0 END"
                    ),
                    [],
                )?;
                raw.clone()
            }
            // A column mixing text and numbers: every cell must be text to compare with text.
            ("text", _) if !table.written => format!("CAST({raw} AS TEXT)"),
            _ => raw.clone(),
        };
        typed.push(match kind {
            "text" => format!("{raw} TEXT"),
            "integer" | "number" if !table.written || chosen.is_some() => format!("{raw} NUMERIC"),
            _ => raw,
        });
        shown.push(format!("{value} AS {}", quote_name(&column.name)));
        connection.execute(
            "INSERT INTO kinds VALUES (?1, ?2, ?3)",
            (at as i64, &column.name, kind),
        )?;
    }
    connection.execute(
        &format!("CREATE VIEW rows AS SELECT {} FROM raw", shown.join(", ")),
        [],
    )?;
    // The declared type is what makes SQLite turn `28` into `'28'` when compared with a text column. The kind is only known
    // after reading the whole file, and every cell already has it, so only the declaration needs fixing.
    connection.pragma_update(None, "writable_schema", true)?;
    connection.execute(
        "UPDATE sqlite_schema SET sql = ?1 WHERE name = 'raw'",
        [format!("CREATE TABLE raw ({})", typed.join(", "))],
    )?;
    connection.pragma_update(None, "writable_schema", false)?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    connection.execute(
        "INSERT INTO meta VALUES (?1, ?2, ?3)",
        (table.rows as i64, ragged as i64, now.as_secs() as i64),
    )?;
    connection.execute_batch("COMMIT")?;
    Ok(())
}
