//! Kết quả của một câu nằm trong một file SQLite riêng, để giao diện đọc theo trang và lần chạy
//! collection lấy từng dòng mà không giữ cả triệu dòng trong bộ nhớ.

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

/// Số dòng ghi xong thì người đọc thấy được.
const BATCH: u64 = 2000;

#[derive(Clone, Debug)]
pub struct ResultStore {
    dir: PathBuf,
    held: Arc<Held>,
}

/// Kết quả chỉ nằm trong bộ nhớ, mỗi cái sống nhờ một kết nối giữ ở đây.
#[derive(Debug)]
struct Held {
    /// Tên trong bộ nhớ là chung cho cả tiến trình, nên mỗi kho một tiền tố.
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

    /// Kết quả `id` tạo sau lời gọi này không chạm tới đĩa, dành cho câu mang giá trị bí mật. Người
    /// đọc chỉ vào được khi đã ghi xong.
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

    /// `cap` là số dòng nhiều nhất được giữ. `seen` được gọi mỗi khi người đọc thấy thêm dòng.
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

    /// Dọn kết quả còn sót từ lần chạy app trước.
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
    rows: u64,
    cap: u64,
    seen: Box<dyn FnMut(u64) + 'a>,
    /// Người đọc xem được phần đã ghi trong lúc còn ghi tiếp.
    live: bool,
    truncated: bool,
}

impl Sink for Writer<'_> {
    fn column(&mut self, column: Column) -> Result<(), Trouble> {
        self.connection.execute(
            "INSERT INTO columns VALUES (?1, ?2, ?3)",
            params![self.width as i64, column.name, column.kind],
        )?;
        let sql = if self.width == 0 {
            "CREATE TABLE r (c0)".to_owned()
        } else {
            format!("ALTER TABLE r ADD COLUMN c{}", self.width)
        };
        self.connection.execute(&sql, [])?;
        self.width += 1;
        Ok(())
    }

    fn row(&mut self, mut cells: Vec<Cell>) -> Result<bool, Trouble> {
        if self.width == 0 {
            return Ok(true);
        }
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
    /// Số dòng đã giữ, và còn dòng nào bị bỏ vì quá trần không.
    pub fn finish(mut self) -> Result<(u64, bool), Trouble> {
        if self.truncated {
            self.connection
                .execute("INSERT INTO cut VALUES (?1)", [self.cap as i64])?;
        }
        self.connection.execute_batch("COMMIT")?;
        (self.seen)(self.rows);
        Ok((self.rows, self.truncated))
    }
}

#[derive(Clone, Debug)]
pub struct Page {
    pub columns: Vec<Column>,
    /// Số dòng khi chưa lọc.
    pub rows: u64,
    pub found: u64,
    /// Số thứ tự trong kết quả, tính từ 0, và các ô.
    pub page: Vec<(u64, Vec<Cell>)>,
    pub truncated: bool,
}

fn reader(db: &Path) -> Result<Connection, Trouble> {
    let gone = || Trouble::missing("kết quả này không còn, hãy chạy lại câu");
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

fn columns(connection: &Connection) -> Result<Vec<Column>, Trouble> {
    let mut statement = connection.prepare("SELECT name, kind FROM columns ORDER BY at")?;
    let columns = statement.query_map([], |row| {
        Ok(Column {
            name: row.get(0)?,
            kind: row.get(1)?,
        })
    })?;
    Ok(columns.collect::<Result<_, _>>()?)
}

fn cells(row: &rusqlite::Row<'_>, columns: &[Column]) -> rusqlite::Result<Vec<Cell>> {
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

/// Cột của kết quả và số dòng đang có.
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

fn count(connection: &Connection) -> rusqlite::Result<u64> {
    connection.query_row("SELECT coalesce(max(rowid), 0) FROM r", [], |row| {
        row.get::<_, i64>(0).map(i64::unsigned_abs)
    })
}

/// Một trang, có xếp và lọc. `sort` là số thứ tự cột và có xếp giảm dần không.
pub fn page(
    db: &Path,
    from: u64,
    count_wanted: u64,
    sort: Option<(usize, bool)>,
    filter: &str,
) -> Result<Page, Trouble> {
    let connection = reader(db)?;
    let columns = columns(&connection)?;
    let truncated =
        connection.query_row("SELECT count(*) FROM cut", [], |row| row.get::<_, i64>(0))? > 0;
    if columns.is_empty() {
        return Ok(Page {
            columns,
            rows: 0,
            found: 0,
            page: vec![],
            truncated,
        });
    }
    let rows = count(&connection)?;
    let filter = filter.to_lowercase();
    // Lọc theo đúng chữ bảng đang hiện: cột đúng sai được giữ dạng 1, 0.
    let matches: Vec<String> = (columns.iter().enumerate())
        .map(|(at, column)| {
            let shown = match column.kind.as_str() {
                "boolean" => {
                    format!("CASE c{at} WHEN 1 THEN 'true' WHEN 0 THEN 'false' ELSE c{at} END")
                }
                _ => format!("c{at}"),
            };
            format!("instr(fold({shown}), ?1) > 0")
        })
        .collect();
    // Không lọc thì tham số vẫn phải có chỗ dùng.
    let wanted = if filter.is_empty() {
        "?1 = ''".to_owned()
    } else {
        format!("({})", matches.join(" OR "))
    };
    let found = if filter.is_empty() {
        rows
    } else {
        connection.query_row(
            &format!("SELECT count(*) FROM r WHERE {wanted}"),
            [&filter],
            |row| row.get::<_, i64>(0).map(i64::unsigned_abs),
        )?
    };
    let order = match sort.filter(|(column, _)| *column < columns.len()) {
        Some((column, descending)) => {
            let way = if descending { "DESC" } else { "ASC" };
            format!("c{column} IS NULL, c{column} {way}, rowid")
        }
        None => "rowid".into(),
    };
    // Cuộn tới cuối một bảng không xếp, không lọc thì nhảy thẳng tới dòng đó.
    let (wanted, offset) = if sort.is_none() && filter.is_empty() {
        (format!("{wanted} AND rowid > {from}"), 0)
    } else {
        (wanted, from)
    };
    let sql = format!(
        "SELECT rowid, * FROM r WHERE {wanted} ORDER BY {order} LIMIT {count_wanted} OFFSET {offset}"
    );
    let mut statement = connection.prepare(&sql)?;
    let page = statement
        .query_map([&filter], |row| {
            let at = row.get::<_, i64>(0)?.unsigned_abs() - 1;
            Ok((at, cells(row, &columns)?))
        })?
        .collect::<Result<_, _>>()?;
    Ok(Page {
        columns,
        rows,
        found,
        page,
        truncated,
    })
}

/// Đọc từng dòng theo số thứ tự, giữ kết nối mở giữa các lần.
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

    /// Đưa mọi dòng tới `sink`, ví dụ để xuất ra file.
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
