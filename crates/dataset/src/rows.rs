//! The result of a view as the data of each iteration of a run, read row by row on demand.

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, PoisonError, atomic::AtomicBool},
};

use s1post_core::{Scope, Variable};
use s1post_runner::DataRows;
use s1post_store::{DatasetDoc, new_id};
use serde_json::Value;

use crate::{
    Cache, Cell, Files, Known, Query, ResultStore, RowReader, Trouble, ask,
    read::{former_names, place_in_source},
    view_sql,
};

/// Every row is kept, because the user wants to run the whole view.
const EVERY: u64 = u32::MAX as u64;

/// Which view to use as data.
pub struct RowsOf<'a> {
    pub dataset: &'a DatasetDoc,
    /// ID or name of a view or source.
    pub view: &'a str,
    /// Values for the `?` placeholders, variables allowed.
    pub params: &'a [String],
}

/// Keeps the result file until the run no longer needs it.
#[derive(Debug)]
pub struct ViewRows {
    reader: Mutex<RowReader>,
    len: u32,
    store: ResultStore,
    id: String,
    /// Requests and scripts saved with the names unnamed columns had before still read them.
    former: BTreeMap<String, String>,
}

impl Drop for ViewRows {
    fn drop(&mut self) {
        self.store.remove(&self.id);
    }
}

/// Run the view once.
pub fn view_rows(
    cache: &Cache,
    files: Files<'_>,
    wanted: &RowsOf<'_>,
    known: &Known<'_>,
    store: ResultStore,
    stop: &Arc<AtomicBool>,
) -> Result<ViewRows, Trouble> {
    let typed = view_sql(wanted.dataset, wanted.view)?;
    let params: Vec<Cell> = wanted.params.iter().map(|text| known.param(text)).collect();
    let bound = known.bind(&typed, &params)?;
    let query = Query {
        dataset: wanted.dataset,
        files,
        bound: &bound,
        typed: &typed,
        timeout: std::time::Duration::from_secs(60),
    };
    let id = new_id();
    if bound.has_secret() {
        store.hold_in_memory(&id)?;
    }
    let mut writer = store.create(&id, EVERY, Box::new(|_| {}))?;
    let ran = ask(cache, &query, stop, &mut writer, &mut |_, _, _| {})
        .and_then(|()| writer.finish())
        .and_then(|_| RowReader::open(&store.path(&id)));
    let reader = match ran {
        Ok(reader) if reader.rows > 0 => reader,
        other => {
            store.remove(&id);
            let name = wanted
                .dataset
                .view(wanted.view)
                .map(|view| view.name.as_str());
            let name = name.unwrap_or(wanted.view);
            return Err(other
                .err()
                .unwrap_or_else(|| Trouble::missing(format!("view “{name}” returned no rows"))));
        }
    };
    let len = u32::try_from(reader.rows).unwrap_or(u32::MAX);
    let names: Vec<&str> = (reader.columns.iter())
        .map(|column| column.name.as_str())
        .collect();
    let former = former_names(&names, |_, name| place_in_source(name))
        .into_iter()
        .map(|(at, former)| (former, names[at].to_owned()))
        .collect();
    Ok(ViewRows {
        former,
        reader: Mutex::new(reader),
        len,
        store,
        id,
    })
}

impl DataRows for ViewRows {
    fn len(&self) -> u32 {
        self.len
    }

    fn row(&self, at: u32) -> Result<Scope, String> {
        let reader = self.reader.lock().unwrap_or_else(PoisonError::into_inner);
        let cells = reader
            .row(at.into())
            .map_err(|trouble| format!("could not read row {} of the view: {trouble}", at + 1))?;
        let values = reader.columns.iter().zip(&cells).map(|(column, cell)| {
            // A NULL placed into a request becomes an empty string, like an empty cell of a data file.
            let value = match cell {
                Cell::Null => Value::String(String::new()),
                cell => cell.to_json(),
            };
            Variable::new(column.name.clone(), value)
        });
        Ok(Scope {
            values: values.collect(),
            former: self.former.clone(),
            ..Scope::default()
        })
    }
}
