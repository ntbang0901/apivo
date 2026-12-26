//! `s1post dataset view` và `query`: câu SQL đã lưu và câu hỏi gõ tay.

use std::{
    io::{self, Write},
    path::Path,
    sync::Arc,
    time::Duration,
};

use anyhow::{Context, Result};
use s1post_core::{Scopes, Variable};
use s1post_dataset::{
    Cell, Files, Query, RowReader, Sink, Trouble, ask, carries_secret, cell_of_text, check,
    sql::{self, Dialect},
    view_sql,
};
use s1post_http::ClientConfig;
use s1post_model::substitute;
use s1post_store::{ViewDoc, new_id};
use serde_json::{Value, json};

use super::{
    Found, Shelf,
    command::{Out, plain},
    find, save,
};
use crate::{
    args::{CreateViewArgs, ParamArgs, UpdateViewArgs, ViewArgs, ViewCommand},
    load::{self, Loader},
    text::{clean, line, table, widen},
};

/// Câu gõ ở dòng lệnh chạy lâu nhất chừng này.
const TIMEOUT: Duration = Duration::from_secs(600);
/// Độ rộng cột lấy từ chừng này dòng đầu.
const MEASURED: u64 = 200;

pub(super) async fn command(command: ViewCommand, shelf: &Shelf, out: &Out) -> Result<()> {
    match command {
        ViewCommand::List(args) => list(&find(&args.dataset, None)?, out),
        ViewCommand::Create(args) => create(args, shelf, out),
        ViewCommand::Update(args) => update(args, shelf, out),
        ViewCommand::Delete(args) => delete(&args, out),
        ViewCommand::Run(args) => {
            let found = find(&args.which.dataset, None)?;
            let typed = view_sql(&found.doc, &args.which.view)?;
            answer(&found, &typed, &args.values, shelf, out).await
        }
    }
}

fn list(found: &Found, out: &Out) -> Result<()> {
    let views: Vec<Value> = found
        .doc
        .views
        .iter()
        .map(|view| json!({"id": view.id, "name": view.name, "query": view.query}))
        .collect();
    out.done(json!({"views": views}), || {
        if views.is_empty() {
            return "Dataset chưa có view nào.\n".to_owned();
        }
        let mut rows = vec![vec!["TÊN".to_owned(), "SQL".to_owned(), "ID".to_owned()]];
        rows.extend(views.iter().map(|one| {
            let query: Vec<&str> = one["query"]
                .as_str()
                .unwrap_or("")
                .split_whitespace()
                .collect();
            vec![plain(&one["name"]), query.join(" "), plain(&one["id"])]
        }));
        table(&rows)
    })
}

fn create(args: CreateViewArgs, shelf: &Shelf, out: &Out) -> Result<()> {
    let mut found = find(&args.dataset, None)?;
    let name = args
        .name
        .or(args.view)
        .unwrap_or_default()
        .trim()
        .to_owned();
    if !args.no_validate {
        validate(&found, &args.query, shelf)?;
    }
    let view = ViewDoc {
        id: new_id(),
        name: name.clone(),
        query: args.query,
        ..ViewDoc::default()
    };
    let id = view.id.clone();
    found.doc.views.push(view);
    if let Some(problem) = found.doc.name_clash() {
        return Err(Trouble::refused(problem).into());
    }
    save(&found)?;
    out.done(json!({"id": id, "name": name}), || {
        format!("Đã lưu view {name}.\n")
    })
}

fn update(args: UpdateViewArgs, shelf: &Shelf, out: &Out) -> Result<()> {
    let mut found = find(&args.which.dataset, None)?;
    let id = view_of(&found, &args.which.view)?.id.clone();
    if args.name.is_none() && args.query.is_none() {
        return Err(Trouble::other("chưa nói đổi gì: --name hay --query").into());
    }
    if let Some(query) = &args.query
        && !args.no_validate
    {
        validate(&found, query, shelf)?;
    }
    let view = found
        .doc
        .views
        .iter_mut()
        .find(|view| view.id == id)
        .context("dataset không còn view này")?;
    if let Some(name) = args.name {
        view.name = name.trim().to_owned();
    }
    if let Some(query) = args.query {
        view.query = query;
    }
    let name = view.name.clone();
    if let Some(problem) = found.doc.name_clash() {
        return Err(Trouble::refused(problem).into());
    }
    save(&found)?;
    out.done(json!({"id": id, "name": name}), || {
        format!("Đã sửa view {name}.\n")
    })
}

fn delete(args: &ViewArgs, out: &Out) -> Result<()> {
    let mut found = find(&args.dataset, None)?;
    let view = view_of(&found, &args.view)?.clone();
    found.doc.views.retain(|one| one.id != view.id);
    save(&found)?;
    let data = json!({"id": view.id, "name": view.name, "query": view.query});
    // In lại câu để lỡ tay thì tạo lại được.
    out.done(data, || {
        format!("Đã xóa view {}. Câu của nó:\n{}\n", view.name, view.query)
    })
}

fn view_of<'a>(found: &'a Found, wanted: &str) -> Result<&'a ViewDoc, Trouble> {
    let view = found.doc.view(wanted);
    view.ok_or_else(|| Trouble::missing(format!("không có view nào tên {wanted}")))
}

/// Chuẩn bị câu trên dữ liệu thật để bắt sai cú pháp, sai tên bảng, tên cột. Biến và `?` chưa cần
/// giá trị.
fn validate(found: &Found, typed: &str, shelf: &Shelf) -> Result<(), Trouble> {
    let wanted = sql::placeholders(typed, Dialect::Sqlite)?;
    let any = |_: &str| Some(String::new());
    let bound = sql::bind(typed, &vec![Cell::Null; wanted], &any, Dialect::Sqlite)?;
    let query = Query {
        dataset: &found.doc,
        files: files(&found.root),
        bound: &bound,
        typed,
        timeout: TIMEOUT,
    };
    check(&shelf.cache(), &query, &Arc::default())
}

/// Người gõ lệnh tự chỉ dataset, nên file ngoài workspace cũng đọc.
fn files(root: &Path) -> Files<'_> {
    Files {
        root,
        outside: &|_| true,
    }
}

async fn variables(values: &ParamArgs) -> Result<Scopes> {
    let loader = Loader::new(ClientConfig::default(), true);
    let mut loaded = vec![];
    for path in &values.environment {
        loaded.push(loader.scope(path).await?);
    }
    let mut environment = load::merge(loaded);
    for (name, value) in &values.env_var {
        load::put(&mut environment, Variable::new(name, value.as_str()));
    }
    Ok(Scopes {
        environment,
        ..Scopes::default()
    })
}

/// Chạy một câu rồi in mọi dòng.
pub(super) async fn answer(
    found: &Found,
    typed: &str,
    values: &ParamArgs,
    shelf: &Shelf,
    out: &Out,
) -> Result<()> {
    let scopes = variables(values).await?;
    let known = |name: &str| s1post_dataset::variable(&scopes, &|_| None, name);
    let params: Vec<Cell> = values
        .params
        .iter()
        .map(|one| cell_of_text(&substitute(one, &known, &mut vec![])))
        .collect();
    let bound = sql::bind(typed, &params, &known, Dialect::Sqlite)?;
    let query = Query {
        dataset: &found.doc,
        files: files(&found.root),
        bound: &bound,
        typed,
        timeout: TIMEOUT,
    };
    // Giữ kết quả lại rồi mới in, để câu hỏng giữa chừng không để lại JSON cụt.
    let store = shelf.results();
    let id = new_id();
    if carries_secret(&scopes, &bound) {
        store.hold_in_memory(&id)?;
    }
    let mut writer = store.create(&id, u64::from(u32::MAX), Box::new(|_| {}))?;
    ask(
        &shelf.cache(),
        &query,
        &Arc::default(),
        &mut writer,
        &mut |_, _, _| {},
    )?;
    writer.finish()?;
    let reader = RowReader::open(&store.path(&id))?;
    let mut printer = Printer::new(&reader, out.json)?;
    let printed = reader.replay(&mut printer).map_err(anyhow::Error::from);
    printed.and_then(|()| printer.finish())
}

/// In từng dòng ra stdout, không giữ cả bảng trong bộ nhớ.
struct Printer {
    out: io::BufWriter<io::StdoutLock<'static>>,
    json: bool,
    widths: Vec<usize>,
    rows: u64,
    /// Chương trình đọc đã đóng ống.
    closed: bool,
}

impl Printer {
    fn new(reader: &RowReader, json: bool) -> Result<Self> {
        let mut printer = Self {
            out: io::BufWriter::new(io::stdout().lock()),
            json,
            widths: vec![],
            rows: 0,
            closed: false,
        };
        if json {
            printer.write(&format!(
                "{{\"ok\":true,\"columns\":{},\"rows\":[",
                serde_json::to_string(&reader.columns)?
            ));
            return Ok(printer);
        }
        let names: Vec<String> = reader
            .columns
            .iter()
            .map(|column| shown(&column.name))
            .collect();
        widen(&mut printer.widths, &names);
        for at in 0..reader.rows.min(MEASURED) {
            widen(&mut printer.widths, &shown_row(&reader.row(at)?));
        }
        if !names.is_empty() {
            let header = line(&printer.widths, &names);
            printer.write(&header);
        }
        Ok(printer)
    }

    fn write(&mut self, text: &str) {
        if !self.closed && self.out.write_all(text.as_bytes()).is_err() {
            self.closed = true;
        }
    }

    fn finish(mut self) -> Result<()> {
        if self.json {
            let end = format!("],\"rowCount\":{}}}\n", self.rows);
            self.write(&end);
        }
        match self.out.flush() {
            Err(error) if error.kind() != io::ErrorKind::BrokenPipe => {
                Err(error).context("không ghi được ra stdout")
            }
            _ => {
                if !self.json && !self.closed {
                    let _ = writeln!(io::stderr(), "{} dòng", self.rows);
                }
                Ok(())
            }
        }
    }
}

impl Sink for Printer {
    fn column(&mut self, _: s1post_dataset::Column) -> Result<(), Trouble> {
        Ok(())
    }

    fn row(&mut self, cells: Vec<Cell>) -> Result<bool, Trouble> {
        let text = if self.json {
            let gap = if self.rows == 0 { "" } else { "," };
            let cells: Vec<Value> = cells.iter().map(Cell::to_json).collect();
            format!("{gap}{}", Value::Array(cells))
        } else {
            line(&self.widths, &shown_row(&cells))
        };
        self.rows += 1;
        self.write(&text);
        Ok(!self.closed)
    }
}

fn shown_row(cells: &[Cell]) -> Vec<String> {
    cells.iter().map(|cell| shown(&cell.to_text())).collect()
}

/// Một ô trên một dòng, không để dữ liệu điều khiển được terminal.
fn shown(text: &str) -> String {
    clean(text).replace(['\n', '\t'], " ")
}
