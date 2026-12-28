//! Content shown as rows: tables, and the events of `text/event-stream`.

use std::{collections::HashMap, sync::Arc};

use s1post_inspect::{
    sse,
    table::{CellKind, Table},
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::view::{View, ViewOf};
use crate::{ApiError, ctx::Ctx, route::Route, space::lock};

/// Longer cells or events send only their head; the rest is asked separately.
pub(crate) const LONGEST_CELL: usize = 200;
const LONGEST_EVENT: usize = 2000;
pub(crate) const MOST_ROWS: usize = 1000;

pub(super) fn routes() -> Vec<Route> {
    vec![
        Route::new("response.table", table),
        Route::new("response.row", row),
        Route::new("response.events", events),
        Route::new("response.event", event),
    ]
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct ReadTable {
    view: ViewOf,
    /// Index of the sort column.
    sort: Option<usize>,
    #[serde(default)]
    descending: bool,
    /// Only rows containing this text.
    #[serde(default)]
    filter: String,
    from: usize,
    count: usize,
}

#[derive(Serialize, TS)]
struct TablePage {
    columns: Vec<String>,
    /// Rows before filtering.
    rows: usize,
    /// Rows left after filtering.
    found: usize,
    page: Vec<TableRow>,
}

#[derive(Serialize, TS)]
pub(crate) struct TableRow {
    /// Which row of the original, from 0.
    pub index: usize,
    pub cells: Vec<TableCell>,
}

#[derive(Serialize, TS)]
pub(crate) struct TableCell {
    pub kind: TableCellKind,
    pub text: String,
    /// `text` is only the head.
    pub cut: bool,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "lowercase")]
pub(crate) enum TableCellKind {
    /// This row lacks that field.
    Missing,
    /// A number, `true`, `false`, `null`.
    Word,
    Text,
    /// An object or array, as JSON.
    Nested,
}

/// `null` when the content is not tabular.
async fn table(ctx: Ctx, params: ReadTable) -> Result<Option<TablePage>, ApiError> {
    let ReadTable {
        view,
        sort,
        descending,
        filter,
        from,
        count,
    } = params;
    ctx.look(view, move |view| {
        let Some(table) = view.table() else {
            return Ok(None);
        };
        let order = order(view, table, sort.map(|column| (column, descending)), filter);
        let page = order.iter().skip(from).take(count.min(MOST_ROWS));
        Ok(Some(TablePage {
            columns: table.columns.clone(),
            rows: table.len(),
            found: order.len(),
            page: page
                .map(|index| table_row(table, *index as usize))
                .collect(),
        }))
    })
    .await
}

/// Sorting the whole table is slow, while scrolling only needs the existing order.
fn order(view: &View, table: &Table, sort: Option<(usize, bool)>, filter: String) -> Arc<[u32]> {
    let mut known = lock(&view.order);
    let wanted = (sort, filter);
    if let Some((_, order)) = known.as_ref().filter(|(key, _)| *key == wanted) {
        return order.clone();
    }
    let order: Arc<[u32]> = table.order(wanted.0, &wanted.1).into();
    *known = Some((wanted, order.clone()));
    order
}

fn table_row(table: &Table, index: usize) -> TableRow {
    let cell = |column| {
        let (kind, text) = table.cell(index, column);
        let (text, cut) = head(&text, LONGEST_CELL);
        TableCell {
            kind: match kind {
                CellKind::Missing => TableCellKind::Missing,
                CellKind::Word => TableCellKind::Word,
                CellKind::Text => TableCellKind::Text,
                CellKind::Nested => TableCellKind::Nested,
            },
            text,
            cut,
        }
    };
    TableRow {
        index,
        cells: (0..table.columns.len()).map(cell).collect(),
    }
}

/// The head of the text, and whether the text is longer.
pub(crate) fn head(text: &str, limit: usize) -> (String, bool) {
    match text.char_indices().nth(limit) {
        Some((end, _)) => (text[..end].to_owned(), true),
        None => (text.to_owned(), false),
    }
}

#[derive(Deserialize, TS)]
struct ReadRow {
    view: ViewOf,
    index: usize,
}

/// Every cell of one row, intact.
async fn row(ctx: Ctx, params: ReadRow) -> Result<Vec<String>, ApiError> {
    let ReadRow { view, index } = params;
    ctx.look(view, move |view| {
        let table = view.table().filter(|table| index < table.len());
        let table =
            table.ok_or_else(|| ApiError::invalid(format!("the table has no row {index}")))?;
        let columns = 0..table.columns.len();
        Ok(columns
            .map(|column| table.cell(index, column).1.into_owned())
            .collect())
    })
    .await
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
struct ReadEvents {
    view: ViewOf,
    /// Only this type.
    kind: Option<String>,
    /// Only events containing this text in type, id or data.
    #[serde(default)]
    filter: String,
    from: usize,
    count: usize,
}

#[derive(Serialize, TS)]
struct EventPage {
    /// Types present in the response, in order of appearance.
    kinds: Vec<EventKind>,
    total: usize,
    /// Events left after filtering.
    found: usize,
    page: Vec<StreamEvent>,
}

#[derive(Serialize, TS)]
struct EventKind {
    name: String,
    count: usize,
}

#[derive(Serialize, TS)]
struct StreamEvent {
    /// Which one in the response, from 0.
    index: usize,
    kind: String,
    id: String,
    data: String,
    /// `data` is only the head.
    cut: bool,
    /// Milliseconds the server asked to wait before reconnecting.
    retry: Option<u64>,
    /// The connection closed before this event was complete.
    unfinished: bool,
    /// Milliseconds after headers. `null` when unknown.
    at: Option<u32>,
}

async fn events(ctx: Ctx, params: ReadEvents) -> Result<EventPage, ApiError> {
    let ReadEvents {
        view,
        kind,
        filter,
        from,
        count,
    } = params;
    ctx.events_of(view, move |events, arrivals| {
        let mut kinds: Vec<EventKind> = vec![];
        let mut places: HashMap<&str, usize> = HashMap::new();
        for event in events {
            let place = *places.entry(&event.kind).or_insert_with(|| {
                kinds.push(EventKind {
                    name: event.kind.clone(),
                    count: 0,
                });
                kinds.len() - 1
            });
            kinds[place].count += 1;
        }
        let wanted = filter.trim().to_lowercase();
        let has = |text: &str| text.to_lowercase().contains(&wanted);
        let found: Vec<_> = events
            .iter()
            .enumerate()
            .filter(|(_, event)| kind.as_ref().is_none_or(|kind| *kind == event.kind))
            .filter(|(_, event)| {
                wanted.is_empty() || has(&event.data) || has(&event.kind) || has(&event.id)
            })
            .collect();
        let page = found.iter().skip(from).take(count.min(MOST_ROWS));
        let page = page.map(|(index, event)| {
            let (data, cut) = head(&event.data, LONGEST_EVENT);
            StreamEvent {
                index: *index,
                kind: event.kind.clone(),
                id: event.id.clone(),
                data,
                cut,
                retry: event.retry,
                unfinished: event.cut,
                at: arrivals.get(*index).copied(),
            }
        });
        Ok(EventPage {
            kinds,
            total: events.len(),
            found: found.len(),
            page: page.collect(),
        })
    })
    .await
}

impl Ctx {
    /// A response's events, even while it is arriving.
    async fn events_of<T, F>(&self, of: ViewOf, work: F) -> Result<T, ApiError>
    where
        T: Send + 'static,
        F: FnOnce(&[sse::Event], &[u32]) -> Result<T, ApiError> + Send + 'static,
    {
        if let Some(live) = self.app.responses().live(&of.id) {
            return tokio::task::spawn_blocking(move || live.events(work)).await?;
        }
        let response = self.response(&of.id)?;
        self.look(of, move |view| work(view.events(), &response.arrivals))
            .await
    }
}

/// One event's data, intact.
async fn event(ctx: Ctx, params: ReadRow) -> Result<String, ApiError> {
    let ReadRow { view, index } = params;
    ctx.events_of(view, move |events, _| {
        let event = events.get(index);
        let event = event.ok_or_else(|| ApiError::invalid(format!("there is no event {index}")))?;
        Ok(event.data.clone())
    })
    .await
}
