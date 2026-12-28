//! One page of a result, sorted and filtered.

use std::{
    path::Path,
    sync::{Arc, Mutex, PoisonError},
};

use rusqlite::Connection;

use crate::{
    Cell, Column, Trouble,
    results::{cells, columns, count, reader},
};

#[derive(Clone, Debug)]
pub struct Page {
    pub columns: Vec<Column>,
    /// Row count before filtering.
    pub rows: u64,
    pub found: u64,
    /// Position in the result, from 0, and the cells.
    pub page: Vec<(u64, Vec<Cell>)>,
    pub truncated: bool,
}

/// The sorting and filtering the user picked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Order {
    /// Column index, and whether the order is descending.
    pub sort: Option<(usize, bool)>,
    pub filter: String,
}

/// Row order after sorting and filtering. Each result keeps one between page reads, or every scroll would sort a million
/// rows again.
#[derive(Debug, Default)]
pub struct Arranged(Mutex<Option<Rows>>);

#[derive(Clone, Debug)]
struct Rows {
    order: Order,
    /// A result still being written keeps growing.
    of: u64,
    ids: Arc<Vec<i64>>,
}

impl Arranged {
    fn ids(
        &self,
        connection: &Connection,
        columns: &[Column],
        rows: u64,
        order: &Order,
    ) -> Result<Arc<Vec<i64>>, Trouble> {
        // Hold the lock while sorting so that pages asked for at the same time sort only once.
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(kept) = kept.as_ref()
            && kept.of == rows
            && kept.order == *order
        {
            return Ok(kept.ids.clone());
        }
        let sql = format!(
            "SELECT rowid FROM r WHERE rowid <= {rows} AND {} ORDER BY {}",
            matching(columns, &order.filter),
            ordering(columns, order.sort)
        );
        let mut statement = connection.prepare(&sql)?;
        let ids = statement
            .query_map([&order.filter], |row| row.get(0))?
            .collect::<Result<Vec<i64>, _>>()?;
        let ids = Arc::new(ids);
        *kept = Some(Rows {
            order: order.clone(),
            of: rows,
            ids: ids.clone(),
        });
        Ok(ids)
    }
}

/// Filter on exactly what the table shows: boolean columns are stored as 1 and 0.
fn matching(columns: &[Column], filter: &str) -> String {
    // The parameter needs a use even without a filter.
    if filter.is_empty() {
        return "?1 = ''".into();
    }
    let cells = columns.iter().enumerate().map(|(at, column)| {
        let shown = if column.kind == "boolean" {
            format!("CASE c{at} WHEN 1 THEN 'true' WHEN 0 THEN 'false' ELSE c{at} END")
        } else {
            format!("c{at}")
        };
        format!("instr(fold({shown}), ?1) > 0")
    });
    format!("({})", cells.collect::<Vec<_>>().join(" OR "))
}

fn ordering(columns: &[Column], sort: Option<(usize, bool)>) -> String {
    match sort.filter(|(column, _)| *column < columns.len()) {
        Some((column, descending)) => {
            let way = if descending { "DESC" } else { "ASC" };
            format!("c{column} IS NULL, c{column} {way}, rowid")
        }
        None => "rowid".into(),
    }
}

pub fn page(
    db: &Path,
    from: u64,
    count_wanted: u64,
    order: &Order,
    arranged: &Arranged,
) -> Result<Page, Trouble> {
    let connection = reader(db)?;
    let columns = columns(&connection)?;
    let truncated =
        connection.query_row("SELECT count(*) FROM cut", [], |row| row.get::<_, i64>(0))? > 0;
    let rows = if columns.is_empty() {
        0
    } else {
        count(&connection)?
    };
    let order = Order {
        filter: order.filter.to_lowercase(),
        ..*order
    };
    let read = |sql: &str, given: &[i64]| -> Result<Vec<(u64, Vec<Cell>)>, Trouble> {
        let mut statement = connection.prepare_cached(sql)?;
        let found = statement.query_map(rusqlite::params_from_iter(given), |row| {
            let at = row.get::<_, i64>(0)?.unsigned_abs() - 1;
            Ok((at, cells(row, &columns)?))
        })?;
        Ok(found.collect::<Result<_, _>>()?)
    };
    let (found, page) = if columns.is_empty() {
        (0, vec![])
    } else if order.filter.is_empty() && (order.sort.is_none() || from == 0) {
        // The first page needs no full sort, only the leading rows.
        let (after, by) = (
            if order.sort.is_none() { from } else { 0 },
            ordering(&columns, order.sort),
        );
        let sql = format!("SELECT rowid, * FROM r WHERE rowid > ?1 ORDER BY {by} LIMIT ?2");
        (rows, read(&sql, &[after as i64, count_wanted as i64])?)
    } else {
        let ids = arranged.ids(&connection, &columns, rows, &order)?;
        let mut page = vec![];
        let shown = (ids.iter()).skip(from as usize).take(count_wanted as usize);
        for id in shown {
            page.extend(read("SELECT rowid, * FROM r WHERE rowid = ?1", &[*id])?);
        }
        (ids.len() as u64, page)
    };
    Ok(Page {
        columns,
        rows,
        found,
        page,
        truncated,
    })
}
