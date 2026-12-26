//! Mỗi nguồn file thành một file SQLite đệm. Khóa gồm đường dẫn, giờ sửa, cỡ và cách đọc, nên file
//! đổi là khóa đổi: không bao giờ hỏi trên bản cũ.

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

/// Đổi khi cách dựng bản đệm đổi.
const VERSION: u32 = 3;
const BATCH: u64 = 50_000;

/// Số byte đã đọc và cỡ của file.
pub type Progress<'a> = &'a mut dyn FnMut(u64, u64);

#[derive(Clone, Debug)]
pub struct Cache {
    dir: PathBuf,
    /// Tổng cỡ các bản đệm được giữ, tính bằng byte.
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

/// Đường dẫn trong file dataset: tính từ thư mục workspace, trừ khi đã là đường đầy đủ.
pub fn resolve(root: &Path, path: &str) -> PathBuf {
    let path = Path::new(path);
    if path.is_absolute() {
        path.to_owned()
    } else {
        root.join(path)
    }
}

/// Nơi đọc file nguồn. Dataset có thể đến từ repo của người khác, nên file ngoài workspace chỉ
/// được đọc khi `outside` đồng ý: không thì một script gửi được file riêng của máy này đi nơi khác.
#[derive(Clone, Copy)]
pub struct Files<'a> {
    pub root: &'a Path,
    pub outside: &'a dyn Fn(&Path) -> bool,
}

impl Files<'_> {
    pub fn open(&self, path: &str) -> Result<PathBuf, Trouble> {
        let file = resolve(self.root, path);
        // Câu lỗi nói đường dẫn như ghi trong dataset, là chỗ người dùng tìm file.
        let real = fs::canonicalize(&file).map_err(|error| read::failed(Path::new(path), error))?;
        let inside = fs::canonicalize(self.root).is_ok_and(|root| real.starts_with(root));
        if inside || (self.outside)(&real) {
            return Ok(file);
        }
        Err(Trouble::refused(format!(
            "file {path} nằm ngoài workspace và chưa được cho đọc trên máy này"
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

    /// Bản đệm của file này, nếu đã nạp.
    pub fn cached(&self, file: &Path, options: &ReadOptions) -> Option<Loaded> {
        let key = key(file, options).ok()?;
        open(&self.dir.join(format!("{key}.db")))
    }

    /// Bỏ bản đệm để lần hỏi sau đọc lại file.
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
        // Hai nơi cùng nạp một khóa thì nơi sau chờ rồi dùng luôn bản vừa xong.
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
        open(&target).ok_or_else(|| Trouble::other("bản đệm vừa tạo không mở được"))
    }

    /// Bản dở của một lần nạp bị tắt ngang. Còn ai giữ khóa của nó thì đang được nạp.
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
                        "ổ đĩa còn {} MB, cần khoảng {} MB để nạp file này",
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
            // Câu đang mở file này vẫn đọc tiếp được, vì hệ điều hành giữ nội dung tới khi đóng.
            if fs::remove_file(path).is_ok() {
                total -= size;
            }
        }
        Ok(())
    }
}

/// Thư mục và file trong đó chứa dữ liệu của người dùng, chỉ chủ máy đọc được.
pub fn private_dir(dir: &Path) -> Result<(), Trouble> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir).map_err(|error| {
        Trouble::file(format!("không tạo được thư mục {}: {error}", dir.display()))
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
    /// Kiểu bị ép của từng cột.
    forced: Vec<Option<ColumnKind>>,
    seen: Vec<Seen>,
    /// Ô là chữ của CSV, phải tự đoán kiểu.
    written: bool,
    rows: u64,
    /// Số cột mà bảng đang có.
    made: usize,
    insert: String,
}

impl Table<'_> {
    /// Bảng có đủ các cột đã biết. Thêm từng cột thì file nghìn cột mất nhiều giây, nên cột nào biết
    /// trước dòng đầu tiên thì tạo cùng lúc.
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
        self.forced.push(kinds::chosen(self.options, &column.name));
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
            name: "cột_1".into(),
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
            // Cột bị ép kiểu đã đổi từng ô lúc nạp.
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
            // Cột lẫn chữ với số: mọi ô phải là chữ thì mới so được với chữ.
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
    // Kiểu khai báo là thứ làm SQLite đổi `28` thành `'28'` khi so với cột chữ. Đọc hết file mới
    // biết kiểu, và mọi ô đã đúng kiểu đó, nên chỉ cần sửa lời khai.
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
