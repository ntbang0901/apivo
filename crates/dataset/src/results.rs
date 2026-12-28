//! The result of a query lives in its own SQLite file, so the UI reads it by page and a collection run
//! takes it row by row without holding a million rows in memory.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use rusqlite::{Connection, OpenFlags, functions::FunctionFlags, params, params_from_iter};
use s1post_store::new_id;

use crate::{Cell, Column, Sink, Trouble, cache};

/// Rows after which readers can see what has been written.
const BATCH: u64 = 2000;

#[derive(Clone, Debug)]
pub struct ResultStore {
    dir: PathBuf,
    held: Arc<Held>,
}

/// In-memory results, each kept alive by a connection held here.
#[derive(Debug)]
struct Held {
    /// Memory names are shared by the whole process, so each store has its own prefix.
    tag: String,
    open: Mutex<HashMap<String, Connection>>,
}

impl ResultStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        let held = Held {
            tag: new_id(),
            open: Mutex::default(),
        };
        Self {
            dir: dir.into(),
            held: Arc::new(held),
        }
    }

    pub fn path(&self, id: &str) -> PathBuf {
        if self.open().contains_key(id) {
            return self.in_memory(id);
        }
        self.dir.join(format!("{id}.db"))
    }

    /// Result `id` created after this call never touches the disk, for a query carrying secret values. Readers
    /// can only get at it once it is fully written.
    pub fn hold_in_memory(&self, id: &str) -> Result<(), Trouble> {
        self.remove(id);
        let keeper = Connection::open(self.in_memory(id))?;
        self.open().insert(id.to_owned(), keeper);
        Ok(())
    }

    fn in_memory(&self, id: &str) -> PathBuf {
        format!("file:/s1post-{}-{id}?vfs=memdb", self.held.tag).into()
    }

    fn open(&self) -> MutexGuard<'_, HashMap<String, Connection>> {
        self.held
            .open
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// `cap` is the most rows kept. `seen` is called whenever readers can see more rows.
    pub fn create<'a>(
        &self,
        id: &str,
        cap: u64,
        seen: Box<dyn FnMut(u64) + 'a>,
    ) -> Result<Writer<'a>, Trouble> {
        let held = self.open().contains_key(id);
        if !held {
            cache::private_dir(&self.dir)?;
            self.remove(id);
            cache::private_file(&self.path(id))?;
        }
        let connection = Connection::open(self.path(id))?;
        connection.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA synchronous=OFF; \
             CREATE TABLE columns (at INTEGER PRIMARY KEY, name TEXT, kind TEXT); \
             CREATE TABLE cut (rows INTEGER); BEGIN",
        )?;
        Ok(Writer {
            connection,
            width: 0,
            made: false,
            rows: 0,
            cap,
            seen,
            live: !held,
            truncated: false,
        })
    }

    pub fn remove(&self, id: &str) {
        self.open().remove(id);
        for end in ["db", "db-wal", "db-shm"] {
            let _ = fs::remove_file(self.dir.join(format!("{id}.{end}")));
        }
    }

    /// Remove results left over from the previous run of the app.
    pub fn clear(&self) {
        self.open().clear();
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return;
        };
        for entry in entries.flatten() {
            let _ = fs::remove_file(entry.path());
        }
    }
}

pub struct Writer<'a> {
    connection: Connection,
    width: usize,
    made: bool,
    rows: u64,
    cap: u64,
    seen: Box<dyn FnMut(u64) + 'a>,
    /// Readers see the part already written while writing goes on.
    live: bool,
    truncated: bool,
}

impl Sink for Writer<'_> {
    fn column(&mut self, column: Column) -> Result<(), Trouble> {
        self.connection.execute(
            "INSERT INTO columns VALUES (?1, ?2, ?3)",
            params![self.width as i64, column.name, column.kind],
        )?;
        self.width += 1;
        Ok(())
    }

    fn row(&mut self, mut cells: Vec<Cell>) -> Result<bool, Trouble> {
        if self.width == 0 {
            return Ok(true);
        }
        self.make_table()?;
        if self.rows >= self.cap {
            self.truncated = true;
            return Ok(false);
        }
        cells.resize(self.width, Cell::Null);
        let marks = vec!["?"; self.width].join(",");
        self.connection
            .prepare_cached(&format!("INSERT INTO r VALUES ({marks})"))?
            .execute(params_from_iter(&cells))?;
        self.rows += 1;
        if self.live && (self.rows.is_multiple_of(BATCH) || self.rows == 100) {
            self.connection.execute_batch("COMMIT; BEGIN")?;
            (self.seen)(self.rows);
        }
        Ok(true)
    }
}

impl Writer<'_> {
    /// Created once all columns are known: adding them one at a time takes seconds for a thousand columns.
    fn make_table(&mut self) -> Result<(), Trouble> {
        if self.made || self.width == 0 {
            return Ok(());
        }
        let cells: Vec<String> = (0..self.width).map(|at| format!("c{at}")).collect();
        let sql = format!("CREATE TABLE r ({})", cells.join(","));
        self.connection.execute(&sql, [])?;
        self.made = true;
        Ok(())
    }

    /// Rows kept, and whether any were dropped for exceeding the cap.
    pub fn finish(mut self) -> Result<(u64, bool), Trouble> {
        self.make_table()?;
        if self.truncated {
            self.connection
                .execute("INSERT INTO cut VALUES (?1)", [self.cap as i64])?;
        }
        self.connection.execute_batch("COMMIT")?;
        (self.seen)(self.rows);
        Ok((self.rows, self.truncated))
    }
}

pub(crate) fn reader(db: &Path) -> Result<Connection, Trouble> {
    let gone = || Trouble::missing("this result is no longer available; run the query again");
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI;
    let connection = Connection::open_with_flags(db, flags).map_err(|_| gone())?;
    connection.busy_timeout(Duration::from_secs(5))?;
    connection.create_scalar_function(
        "fold",
        1,
        FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
        |context| Ok(Cell::of(context.get_raw(0)).to_text().to_lowercase()),
    )?;
    Ok(connection)
}

pub(crate) fn columns(connection: &Connection) -> Result<Vec<Column>, Trouble> {
    let mut statement = connection.prepare("SELECT name, kind FROM columns ORDER BY at")?;
    let columns = statement.query_map([], |row| {
        Ok(Column {
            name: row.get(0)?,
            kind: row.get(1)?,
        })
    })?;
    Ok(columns.collect::<Result<_, _>>()?)
}

pub(crate) fn cells(row: &rusqlite::Row<'_>, columns: &[Column]) -> rusqlite::Result<Vec<Cell>> {
    columns
        .iter()
        .enumerate()
        .map(|(at, column)| {
            Ok(match Cell::of(row.get_ref(at + 1)?) {
                Cell::Int(value) if column.kind == "boolean" => Cell::Bool(value != 0),
                cell => cell,
            })
        })
        .collect()
}

/// Columns of the result and the rows so far.
pub fn shape(db: &Path) -> Result<(Vec<Column>, u64), Trouble> {
    let connection = reader(db)?;
    let columns = columns(&connection)?;
    let rows = if columns.is_empty() {
        0
    } else {
        count(&connection)?
    };
    Ok((columns, rows))
}

pub(crate) fn count(connection: &Connection) -> rusqlite::Result<u64> {
    connection.query_row("SELECT coalesce(max(rowid), 0) FROM r", [], |row| {
        row.get::<_, i64>(0).map(i64::unsigned_abs)
    })
}

/// Read rows by index, keeping the connection open between calls.
#[derive(Debug)]
pub struct RowReader {
    connection: Connection,
    pub columns: Vec<Column>,
    pub rows: u64,
}

impl RowReader {
    pub fn open(db: &Path) -> Result<Self, Trouble> {
        let connection = reader(db)?;
        let columns = columns(&connection)?;
        let rows = if columns.is_empty() {
            0
        } else {
            count(&connection)?
        };
        Ok(Self {
            connection,
            columns,
            rows,
        })
    }

    pub fn row(&self, at: u64) -> Result<Vec<Cell>, Trouble> {
        let mut statement = self
            .connection
            .prepare_cached("SELECT rowid, * FROM r WHERE rowid = ?1")?;
        Ok(statement.query_row([(at + 1) as i64], |row| cells(row, &self.columns))?)
    }

    /// Feed every row to `sink`, for example to export to a file.
    pub fn replay(&self, sink: &mut dyn Sink) -> Result<(), Trouble> {
        for column in &self.columns {
            sink.column(column.clone())?;
        }
        if self.columns.is_empty() {
            return Ok(());
        }
        let mut statement = self
            .connection
            .prepare("SELECT rowid, * FROM r ORDER BY rowid")?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            if !sink.row(cells(row, &self.columns)?)? {
                break;
            }
        }
        Ok(())
    }
}
