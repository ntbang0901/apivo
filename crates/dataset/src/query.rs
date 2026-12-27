//! Hỏi nhiều bản đệm cùng lúc bằng một kết nối SQLite chỉ đọc.

use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use rusqlite::{
    Connection, ErrorCode, OpenFlags, Statement,
    config::DbConfig,
    hooks::{AuthAction, AuthContext, Authorization},
    params_from_iter,
};
use s1post_store::{DatasetDoc, SourceDoc};

use crate::{
    Cache, Cell, Column, Files, Loaded, Sink, Trouble, TroubleKind,
    read::Names,
    sql::{self, Bound, quote_name},
};

/// SQLite chỉ ghép được chừng này file.
const MOST_SOURCES: usize = 10;

/// Một câu hỏi trên một dataset.
pub struct Query<'a> {
    pub dataset: &'a DatasetDoc,
    pub files: Files<'a>,
    pub bound: &'a Bound,
    /// Câu người dùng gõ, để chỉ đúng chỗ sai.
    pub typed: &'a str,
    pub timeout: Duration,
}

/// `progress` là tên nguồn đang nạp, số byte đã đọc và cỡ file.
pub fn ask(
    cache: &Cache,
    query: &Query<'_>,
    stop: &Arc<AtomicBool>,
    sink: &mut dyn Sink,
    progress: &mut dyn FnMut(&str, u64, u64),
) -> Result<(), Trouble> {
    let mut opened = Opened::new(cache, query, stop, progress)?;
    opened.run(query, stop, sink)
}

/// Chỉ chuẩn bị câu, để gạch chân chỗ sai trong lúc soạn.
pub fn check(cache: &Cache, query: &Query<'_>, stop: &Arc<AtomicBool>) -> Result<(), Trouble> {
    let opened = Opened::new(cache, query, stop, &mut |_, _, _| {})?;
    opened.prepare(query).map(drop)
}

struct Opened {
    connection: Connection,
    sources: Vec<(SourceDoc, Loaded)>,
}

impl Opened {
    fn new(
        cache: &Cache,
        query: &Query<'_>,
        stop: &Arc<AtomicBool>,
        progress: &mut dyn FnMut(&str, u64, u64),
    ) -> Result<Self, Trouble> {
        sql::only_reads(&query.bound.sql).map_err(|mut trouble| {
            trouble.at = trouble.at.map(|at| {
                query
                    .bound
                    .original(byte_of(&query.bound.sql, at), query.typed)
            });
            trouble
        })?;
        let all = &query.dataset.sources;
        let used = sql::mentioned(
            &query.bound.sql,
            all.iter().map(|source| source.name.as_str()),
        );
        if used.len() > MOST_SOURCES {
            return Err(Trouble::sql(format!(
                "một câu chỉ dùng được {MOST_SOURCES} nguồn cùng lúc, câu này dùng {}",
                used.len()
            )));
        }
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_CREATE
            | OpenFlags::SQLITE_OPEN_URI;
        let mut connection = Connection::open_in_memory_with_flags(flags)?;
        let mut sources = vec![];
        for (at, index) in used.into_iter().enumerate() {
            let source = &all[index];
            let file = query.files.open(&source.path)?;
            let mut load = || {
                cache.load(&file, &source.read, stop, &mut |done, total| {
                    progress(&source.name, done, total);
                })
            };
            let mut loaded = load()?;
            let attach = |loaded: &Loaded| {
                connection.execute(&format!("ATTACH ?1 AS s{at}"), [uri(&loaded.db)])
            };
            // Bản đệm có thể vừa bị dọn để lấy chỗ.
            if attach(&loaded).is_err() {
                loaded = load()?;
                attach(&loaded)?;
            }
            connection.execute(
                &format!(
                    "CREATE TEMP VIEW {} AS SELECT * FROM s{at}.rows",
                    quote_name(&source.name)
                ),
                [],
            )?;
            sources.push((source.clone(), loaded));
        }
        // Không tắt thì tên cột gõ sai trong nháy kép thành một chuỗi, chứ không phải lỗi.
        connection.set_db_config(DbConfig::SQLITE_DBCONFIG_DQS_DML, false)?;
        connection.set_db_config(DbConfig::SQLITE_DBCONFIG_DQS_DDL, false)?;
        connection.authorizer(Some(reading_only))?;
        Ok(Self {
            connection,
            sources,
        })
    }

    fn prepare(&self, query: &Query<'_>) -> Result<Statement<'_>, Trouble> {
        let prepared = self.connection.prepare(&query.bound.sql);
        let statement = prepared.map_err(|error| self.explain(query, error))?;
        // SQLite nhận cả `:tên`, nhưng không ai đưa giá trị cho nó.
        let named = (1..=statement.parameter_count())
            .filter_map(|at| statement.parameter_name(at))
            .find(|name| !name.starts_with('?'));
        if let Some(name) = named {
            let mut trouble = Trouble::sql(format!(
                "chưa dùng được tham số {name}, hãy viết ?, $1 hoặc biến {{{{{}}}}}",
                &name[1..]
            ));
            trouble.at = find_word(query.typed, name);
            return Err(trouble);
        }
        Ok(statement)
    }

    fn run(
        &mut self,
        query: &Query<'_>,
        stop: &Arc<AtomicBool>,
        sink: &mut dyn Sink,
    ) -> Result<(), Trouble> {
        let deadline = Instant::now() + query.timeout;
        let watched = Arc::clone(stop);
        self.connection.progress_handler(
            1000,
            Some(move || watched.load(Ordering::Relaxed) || Instant::now() >= deadline),
        )?;
        let sources = &self.sources;
        let mut statement = self.prepare(query)?;
        if !statement.readonly() {
            return Err(Trouble::refused(sql::READ_ONLY));
        }
        let origins: Vec<Option<String>> = statement
            .columns_with_metadata()
            .map(|column| kind_of(sources, column.database_name()?, column.origin_name()?))
            .collect();
        let mut names = Names::default();
        let named: Vec<String> = statement
            .column_names()
            .enumerate()
            .map(|(at, name)| names.take(name, at))
            .collect();
        let interrupted = |error: rusqlite::Error| {
            // Bảng `pragma_…` chỉ bị chặn lúc đọc tới, không phải lúc chuẩn bị câu.
            if error.to_string().contains("not authorized") {
                return Trouble::refused(
                    "dataset chỉ hỏi được các nguồn của nó, không hỏi được thông tin của SQLite",
                );
            }
            if error.sqlite_error_code() != Some(ErrorCode::OperationInterrupted) {
                let message = query.bound.hide(error.to_string());
                return Trouble::sql(format!("câu SQL không chạy được: {message}"));
            }
            if stop.load(Ordering::Relaxed) {
                Trouble::stopped()
            } else {
                Trouble::new(
                    TroubleKind::Timeout,
                    format!("câu chạy quá {} giây nên đã dừng", query.timeout.as_secs()),
                )
            }
        };
        let mut rows = statement
            .query(params_from_iter(&query.bound.params))
            .map_err(interrupted)?;
        let mut columns_given = false;
        loop {
            let row = rows.next().map_err(interrupted)?;
            let mut cells = vec![];
            if let Some(row) = row {
                for (at, origin) in origins.iter().enumerate() {
                    let cell = Cell::of(row.get_ref(at)?);
                    cells.push(match cell {
                        Cell::Int(value @ (0 | 1)) if origin.as_deref() == Some("boolean") => {
                            Cell::Bool(value == 1)
                        }
                        cell => cell,
                    });
                }
            }
            if !columns_given {
                columns_given = true;
                for (at, name) in named.iter().enumerate() {
                    let guessed = cells.get(at).map(kind_from);
                    let kind = origins[at].clone().or(guessed.map(str::to_owned));
                    sink.column(Column {
                        name: name.clone(),
                        kind: kind.unwrap_or_else(|| "text".into()),
                    })?;
                }
            }
            if row.is_none() || !sink.row(cells)? {
                return Ok(());
            }
        }
    }

    fn explain(&self, query: &Query<'_>, error: rusqlite::Error) -> Trouble {
        let (message, offset) = match &error {
            rusqlite::Error::SqlInputError { msg, offset, .. } => {
                (msg.clone(), usize::try_from(*offset).ok())
            }
            rusqlite::Error::SqliteFailure(_, Some(message)) => (message.clone(), None),
            other => (other.to_string(), None),
        };
        let message = query.bound.hide(message);
        let columns = self
            .sources
            .iter()
            .flat_map(|(_, loaded)| loaded.columns.iter().map(|column| column.name.as_str()));
        let tables = query
            .dataset
            .sources
            .iter()
            .map(|source| source.name.as_str());
        let after = |head: &str| message.strip_prefix(head).map(str::to_owned);
        let mut trouble = if let Some(name) = after("not authorized to use function: ") {
            Trouble::refused(format!("dataset không cho dùng hàm {name}"))
        } else if message.contains("not authorized") || message.starts_with("cannot modify") {
            Trouble::refused(sql::READ_ONLY)
        } else if let Some(name) = after("no such column: ") {
            // Tên trong nháy kép thì SQLite đoán thêm là người dùng muốn viết một chuỗi.
            let name = name.split(" - should this").next().unwrap_or_default();
            let name = name.trim_matches('"');
            let name = name.rsplit_once('.').map_or(name, |(_, column)| column);
            let used: Vec<&str> = self
                .sources
                .iter()
                .map(|(one, _)| one.name.as_str())
                .collect();
            let place = if used.is_empty() {
                String::new()
            } else {
                format!(" trong {}", used.join(", "))
            };
            suggest(format!("không có cột {name}{place}"), name, columns)
        } else if let Some(name) = after("no such table: ") {
            let lower = name.to_lowercase();
            let written_wrong = query
                .dataset
                .sources
                .iter()
                .any(|source| source.name.to_lowercase() == lower);
            let mut trouble = if written_wrong {
                Trouble::sql(format!(
                    "tên nguồn không đặt trong nháy đơn, hãy viết {}",
                    quote_name(&name)
                ))
            } else {
                suggest(format!("không có nguồn nào tên {name}"), &name, tables)
            };
            trouble.at = find_word(query.typed, &name);
            return trouble;
        } else if let Some(name) = after("no such function: ") {
            Trouble::sql(format!("không có hàm {name}"))
        } else if let Some(name) = after("ambiguous column name: ") {
            Trouble::sql(format!(
                "cột {name} có ở nhiều nguồn, hãy viết kèm tên nguồn"
            ))
        } else if message.contains("incomplete input") {
            Trouble::sql("câu SQL còn dang dở")
        } else if let Some(near) = message
            .strip_suffix(": syntax error")
            .and_then(|head| head.strip_prefix("near "))
        {
            let word = near.trim_matches('"').to_lowercase();
            let mut named = tables.chain(columns);
            if sql::reserved(&word) && named.any(|name| name.to_lowercase() == word) {
                let word = near.trim_matches('"');
                Trouble::sql(format!(
                    "{word} là từ khóa của SQL, muốn gọi nguồn hay cột tên đó thì viết {}",
                    quote_name(word)
                ))
            } else {
                Trouble::sql(format!("sai cú pháp gần {near}"))
            }
        } else {
            Trouble::sql(format!("câu SQL không chạy được: {message}"))
        };
        trouble.at = offset.map(|at| query.bound.original(at, query.typed));
        trouble
    }
}

/// Kiểu của cột nguồn mà một cột kết quả lấy thẳng ra.
fn kind_of(sources: &[(SourceDoc, Loaded)], database: &str, column: &str) -> Option<String> {
    let source: usize = database.strip_prefix('s')?.parse().ok()?;
    let at: usize = column.strip_prefix('c')?.parse().ok()?;
    let (_, loaded) = sources.get(source)?;
    loaded.columns.get(at).map(|column| column.kind.clone())
}

fn reading_only(context: AuthContext<'_>) -> Authorization {
    match context.action {
        AuthAction::Select | AuthAction::Read { .. } | AuthAction::Recursive => {
            Authorization::Allow
        }
        AuthAction::Function { function_name } if function_name != "load_extension" => {
            Authorization::Allow
        }
        _ => Authorization::Deny,
    }
}

fn kind_from(cell: &Cell) -> &'static str {
    match cell {
        Cell::Int(_) => "integer",
        Cell::Real(_) => "number",
        Cell::Bool(_) => "boolean",
        _ => "text",
    }
}

/// Đường dẫn file đặt vào URI, để mở chỉ đọc và khỏi khóa file.
fn uri(path: &Path) -> String {
    let path = path.display().to_string();
    let escaped = path
        .replace('%', "%25")
        .replace('?', "%3f")
        .replace('#', "%23");
    format!("file:{escaped}?mode=ro&immutable=1")
}

fn byte_of(text: &str, char_at: usize) -> usize {
    text.char_indices()
        .nth(char_at)
        .map_or(text.len(), |(at, _)| at)
}

fn find_word(typed: &str, word: &str) -> Option<usize> {
    let lower = typed.to_lowercase();
    let at = lower.find(&word.to_lowercase())?;
    Some(lower[..at].chars().count())
}

fn suggest<'a>(message: String, wrong: &str, known: impl Iterator<Item = &'a str>) -> Trouble {
    let wrong = wrong.to_lowercase();
    let close = known
        .map(|name| (distance(&wrong, &name.to_lowercase()), name))
        .filter(|(far, _)| *far <= 2.max(wrong.chars().count() / 3))
        .min_by_key(|(far, _)| *far);
    let mut trouble = Trouble::sql(message);
    if let Some((_, name)) = close {
        trouble.message = format!("{}. Có phải {name} không?", trouble.message);
    }
    trouble
}

/// Số lần thêm, bớt, đổi một chữ để `a` thành `b`.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, from) in a.chars().enumerate() {
        let mut previous = row[0];
        row[0] = i + 1;
        for (j, to) in b.iter().enumerate() {
            let changed = previous + usize::from(from != *to);
            previous = row[j + 1];
            row[j + 1] = changed.min(previous + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}
