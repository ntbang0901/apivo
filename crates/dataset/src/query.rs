//! Query several caches at once through one read-only SQLite connection.

use std::{
    collections::{HashMap, HashSet},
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
    read::{Names, former_name},
    sql::{self, Bound, quote_name},
};

/// SQLite can only attach this many files.
const MOST_SOURCES: usize = 10;

/// One query against a dataset.
pub struct Query<'a> {
    pub dataset: &'a DatasetDoc,
    pub files: Files<'a>,
    pub bound: &'a Bound,
    /// What the user typed, to point at the error.
    pub typed: &'a str,
    pub timeout: Duration,
}

/// `progress` gets the name of the source being loaded, the bytes read and the file size.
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

/// Only prepare the statement, to underline errors while it is being written.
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
                "one query can use at most {MOST_SOURCES} sources; this one uses {}",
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
            // The cache may just have been evicted to make room.
            if attach(&loaded).is_err() {
                loaded = load()?;
                attach(&loaded)?;
            }
            let view = format!(
                "CREATE TEMP VIEW {} AS SELECT {} FROM s{at}.rows",
                quote_name(&source.name),
                selected(&query.bound.sql, &loaded.columns)
            );
            connection.execute(&view, [])?;
            sources.push((source.clone(), loaded));
        }
        // Otherwise a mistyped column name in double quotes becomes a string instead of an error.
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
        // SQLite accepts `:name` too, but nothing ever supplies its value.
        let named = (1..=statement.parameter_count())
            .filter_map(|at| statement.parameter_name(at))
            .find(|name| !name.starts_with('?'));
        if let Some(name) = named {
            let mut trouble = Trouble::sql(format!(
                "parameter {name} is not supported; use ?, $1 or a {{{{{}}}}} variable",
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
            // `pragma_…` tables are only blocked when read, not when the statement is prepared.
            if error.to_string().contains("not authorized") {
                return Trouble::refused(
                    "a dataset can only query its own sources, not SQLite metadata",
                );
            }
            if error.sqlite_error_code() != Some(ErrorCode::OperationInterrupted) {
                let message = query.bound.hide(error.to_string());
                return Trouble::sql(format!("the SQL query failed: {message}"));
            }
            if stop.load(Ordering::Relaxed) {
                Trouble::stopped()
            } else {
                Trouble::new(
                    TroubleKind::Timeout,
                    format!(
                        "the query ran longer than {} seconds and was stopped",
                        query.timeout.as_secs()
                    ),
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
            Trouble::refused(format!("function {name} is not allowed in a dataset"))
        } else if message.contains("not authorized") || message.starts_with("cannot modify") {
            Trouble::refused(sql::READ_ONLY)
        } else if let Some(name) = after("no such column: ") {
            // For a name in double quotes SQLite also guesses that the user meant a string.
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
                format!(" in {}", used.join(", "))
            };
            suggest(format!("no column named {name}{place}"), name, columns)
        } else if let Some(name) = after("no such table: ") {
            let lower = name.to_lowercase();
            let written_wrong = query
                .dataset
                .sources
                .iter()
                .any(|source| source.name.to_lowercase() == lower);
            let mut trouble = if written_wrong {
                Trouble::sql(format!(
                    "a source name does not go in single quotes; write {}",
                    quote_name(&name)
                ))
            } else {
                suggest(format!("no source named {name}"), &name, tables)
            };
            trouble.at = find_word(query.typed, &name);
            return trouble;
        } else if let Some(name) = after("no such function: ") {
            Trouble::sql(format!("no function named {name}"))
        } else if let Some(name) = after("ambiguous column name: ") {
            Trouble::sql(format!(
                "column {name} exists in several sources; qualify it with the source name"
            ))
        } else if message.contains("incomplete input") {
            Trouble::sql("the SQL query is incomplete")
        } else if let Some(near) = message
            .strip_suffix(": syntax error")
            .and_then(|head| head.strip_prefix("near "))
        {
            let word = near.trim_matches('"').to_lowercase();
            let mut named = tables.chain(columns);
            if sql::reserved(&word) && named.any(|name| name.to_lowercase() == word) {
                let word = near.trim_matches('"');
                Trouble::sql(format!(
                    "{word} is an SQL keyword, to use a source or column with that name write {}",
                    quote_name(word)
                ))
            } else {
                Trouble::sql(format!("syntax error near {near}"))
            }
        } else {
            Trouble::sql(format!("the SQL query failed: {message}"))
        };
        trouble.at = offset.map(|at| query.bound.original(at, query.typed));
        trouble
    }
}

/// What the view of a source selects: everything, except that a column the statement asks for under
/// its former name is given that name.
fn selected(statement: &str, columns: &[Column]) -> String {
    let mut taken: HashSet<String> = (columns.iter())
        .map(|column| column.name.to_lowercase())
        .collect();
    let formers: Vec<(usize, String)> = (columns.iter().enumerate())
        .filter_map(|(at, column)| {
            let base = former_name(&column.name, at)?;
            let mut name = base.clone();
            let mut number = 2;
            // A header of the file may already have the former name.
            while !taken.insert(name.to_lowercase()) {
                name = format!("{base}_{number}");
                number += 1;
            }
            Some((at, name))
        })
        .collect();
    let names = formers
        .iter()
        .flat_map(|(at, former)| [former.as_str(), columns[*at].name.as_str()]);
    let asked: HashSet<usize> = sql::mentioned(statement, names).into_iter().collect();
    // Even indices are former names, odd ones the current name of the same column.
    let renamed: HashMap<usize, (&str, bool)> = (formers.iter().enumerate())
        .filter(|(pair, _)| asked.contains(&(pair * 2)))
        .map(|(pair, (at, former))| (*at, (former.as_str(), asked.contains(&(pair * 2 + 1)))))
        .collect();
    if renamed.is_empty() {
        return "*".to_owned();
    }
    let mut listed = vec![];
    for (at, column) in columns.iter().enumerate() {
        let current = quote_name(&column.name);
        match renamed.get(&at) {
            Some((former, both)) => {
                let aliased = format!("{current} AS {}", quote_name(former));
                listed.extend(both.then_some(current));
                listed.push(aliased);
            }
            None => listed.push(current),
        }
    }
    listed.join(", ")
}

/// The kind of the source column a result column takes directly.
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

/// A file path put into a URI, to open read-only and without locking the file.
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
        trouble.message = format!("{}. Did you mean {name}?", trouble.message);
    }
    trouble
}

/// Number of single character insertions, deletions and changes turning `a` into `b`.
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
