//! Kết quả của một view làm dữ liệu cho các vòng của một lần chạy, đọc từng dòng khi cần.

use std::sync::{Arc, Mutex, PoisonError, atomic::AtomicBool};

use s1post_core::{Scope, Scopes, Variable};
use s1post_model::substitute;
use s1post_runner::DataRows;
use s1post_store::{DatasetDoc, new_id};
use serde_json::Value;

use crate::{
    Cache, Cell, Files, Query, ResultStore, RowReader, Trouble, ask, carries_secret, cell_of_text,
    sql::{self, Dialect},
    view_sql,
};

/// Dòng nào cũng giữ, vì người dùng muốn chạy hết view.
const EVERY: u64 = u32::MAX as u64;

/// Lấy view nào làm dữ liệu.
pub struct RowsOf<'a> {
    pub dataset: &'a DatasetDoc,
    /// ID hoặc tên view hay nguồn.
    pub view: &'a str,
    /// Giá trị cho các `?`, được có biến.
    pub params: &'a [String],
    /// Biến mà `variable` đọc, để biết câu nào mang giá trị bí mật.
    pub scopes: &'a Scopes,
}

/// Giữ file kết quả tới khi lần chạy không cần nữa.
#[derive(Debug)]
pub struct ViewRows {
    reader: Mutex<RowReader>,
    len: u32,
    store: ResultStore,
    id: String,
}

impl Drop for ViewRows {
    fn drop(&mut self) {
        self.store.remove(&self.id);
    }
}

/// Chạy view một lần. `variable` cho giá trị của `{{tên}}` trong câu và trong tham số.
pub fn view_rows(
    cache: &Cache,
    files: Files<'_>,
    wanted: &RowsOf<'_>,
    variable: &dyn Fn(&str) -> Option<String>,
    store: ResultStore,
    stop: &Arc<AtomicBool>,
) -> Result<ViewRows, Trouble> {
    let typed = view_sql(wanted.dataset, wanted.view)?;
    let known = |name: &str| variable(name);
    let params: Vec<Cell> = wanted
        .params
        .iter()
        .map(|text| cell_of_text(&substitute(text, &known, &mut vec![])))
        .collect();
    let bound = sql::bind(&typed, &params, variable, Dialect::Sqlite)?;
    let query = Query {
        dataset: wanted.dataset,
        files,
        bound: &bound,
        typed: &typed,
        timeout: std::time::Duration::from_secs(60),
    };
    let id = new_id();
    if carries_secret(wanted.scopes, &bound) {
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
            return Err(other.err().unwrap_or_else(|| {
                Trouble::missing(format!("view {name} không trả về dòng nào"))
            }));
        }
    };
    let len = u32::try_from(reader.rows).unwrap_or(u32::MAX);
    Ok(ViewRows {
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
            .map_err(|trouble| format!("không đọc được dòng {} của view: {trouble}", at + 1))?;
        let values = reader.columns.iter().zip(&cells).map(|(column, cell)| {
            // NULL ghép vào request thành chuỗi trống, như ô trống trong file dữ liệu.
            let value = match cell {
                Cell::Null => Value::String(String::new()),
                cell => cell.to_json(),
            };
            Variable::new(column.name.clone(), value)
        });
        Ok(Scope {
            values: values.collect(),
            ..Scope::default()
        })
    }
}
