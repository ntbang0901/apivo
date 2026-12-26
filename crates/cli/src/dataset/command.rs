//! `s1post dataset`: nơi vào của các lệnh con, cách in kết quả và báo lỗi.

use std::{
    fs,
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

use anyhow::{Context, Result};
use s1post_dataset::{Files, Loaded, Trouble, TroubleKind};
use s1post_store::{
    DatasetDoc, Doc, Place, SourceDoc, Workspace, dataset_file, new_id, write_dataset_file,
};
use serde_json::{Map, Value, json};

use super::{Found, Shelf, find, source, view, workspace_near};
use crate::{
    args::{
        CreateDatasetArgs, DatasetCommand, DeleteDatasetArgs, GetDatasetArgs, ListDatasetsArgs,
    },
    output::print,
    problem,
    text::clean,
};

/// Trả về mã thoát: hỏng là 1, gõ sai đã bị chặn từ trước với mã 2.
pub async fn command(command: DatasetCommand, json: bool) -> u8 {
    let out = Out { json };
    match run(command, &out).await {
        Ok(()) => 0,
        Err(error) => {
            out.failed(&error);
            1
        }
    }
}

async fn run(command: DatasetCommand, out: &Out) -> Result<()> {
    let shelf = Shelf::new();
    match command {
        DatasetCommand::Create(args) => create(args, out),
        DatasetCommand::List(args) => list(&args, out),
        DatasetCommand::Get(args) => get(&args, &shelf, out),
        DatasetCommand::Delete(args) => delete(&args, out),
        DatasetCommand::Source { command } => source::command(command, &shelf, out),
        DatasetCommand::View { command } => view::command(command, &shelf, out).await,
        DatasetCommand::Query(args) => {
            let found = find(&args.dataset, None)?;
            view::answer(&found, &args.query, &args.values, &shelf, out).await
        }
    }
}

pub(super) struct Out {
    pub json: bool,
}

impl Out {
    /// `data` là object cho `--json`, `text` là những gì người đọc.
    pub fn done(&self, data: Value, text: impl FnOnce() -> String) -> Result<()> {
        if !self.json {
            return print(clean(&text()).as_bytes());
        }
        let mut all = Map::from_iter([("ok".to_owned(), Value::Bool(true))]);
        if let Value::Object(data) = data {
            all.extend(data);
        }
        print(format!("{}\n", Value::Object(all)).as_bytes())
    }

    fn failed(&self, error: &anyhow::Error) {
        let message = problem::explain(error);
        if !self.json {
            let _ = writeln!(io::stderr(), "Lỗi: {}", clean(&message));
            return;
        }
        let trouble = error.downcast_ref::<Trouble>();
        let kind = trouble.map_or(TroubleKind::Other, |trouble| trouble.kind);
        let said = json!({"ok": false, "error": {
            "code": kind,
            "message": message,
            "at": trouble.and_then(|trouble| trouble.at),
        }});
        let _ = print(format!("{said}\n").as_bytes());
    }
}

/// Nạp file của một nguồn. Người gõ lệnh tự chỉ file, nên file ngoài workspace cũng đọc.
pub(super) fn load(shelf: &Shelf, root: &Path, source: &SourceDoc) -> Result<Loaded, Trouble> {
    let file = Files {
        root,
        outside: &|_| true,
    }
    .open(&source.path)?;
    let stop = AtomicBool::new(false);
    shelf
        .cache()
        .load(&file, &source.read, &stop, &mut |_, _| {})
}

fn create(args: CreateDatasetArgs, out: &Out) -> Result<()> {
    let name = args.name.trim().to_owned();
    if name.is_empty() {
        return Err(Trouble::other("--name còn trống").into());
    }
    let doc = DatasetDoc {
        name: name.clone(),
        description: args.description.unwrap_or_default(),
        ..DatasetDoc::default()
    };
    let (id, path) = match args.file {
        Some(file) => (write_new(&file, &doc, args.force)?, file),
        None => add_to_workspace(doc, args.force)?,
    };
    let file = path.display().to_string();
    out.done(json!({"id": id, "name": name, "file": file}), || {
        format!(
            "Đã tạo dataset {name}: {file}\nThêm dữ liệu bằng: s1post dataset source add {} --file FILE\n",
            quoted(&file)
        )
    })
}

fn write_new(file: &Path, doc: &DatasetDoc, force: bool) -> Result<String> {
    let yaml = file
        .extension()
        .is_some_and(|end| end == "yaml" || end == "yml");
    if !yaml {
        return Err(Trouble::other("file dataset phải có đuôi .yaml").into());
    }
    if file.exists() {
        if !force {
            let said = format!("đã có file {}, thêm --force để ghi đè", file.display());
            return Err(Trouble::refused(said).into());
        }
        if dataset_file(file).is_err() {
            let said = format!(
                "{} không phải file dataset nên không được ghi đè",
                file.display()
            );
            return Err(Trouble::refused(said).into());
        }
    }
    if let Some(folder) = file
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
    {
        fs::create_dir_all(folder)
            .with_context(|| format!("không tạo được {}", folder.display()))?;
    }
    let id = new_id();
    write_dataset_file(file, &id, doc)?;
    Ok(id)
}

fn add_to_workspace(doc: DatasetDoc, force: bool) -> Result<(String, PathBuf)> {
    let Some(root) = workspace_near(None) else {
        let said = "không thấy workspace ở đây, hãy ghi đường dẫn file: s1post dataset create thu.yaml --name TÊN";
        return Err(Trouble::missing(said).into());
    };
    let mut space = Workspace::open(&root)?;
    let lower = doc.name.to_lowercase();
    let taken = space.datasets().iter().any(|id| {
        space
            .get(id)
            .is_ok_and(|entry| entry.doc.name().to_lowercase() == lower)
    });
    if taken && !force {
        let said = format!("đã có dataset tên {}, thêm --force nếu vẫn muốn", doc.name);
        return Err(Trouble::refused(said).into());
    }
    let id = space.add(Doc::Dataset(Box::new(doc)), &Place::default())?;
    let path = space.get(&id)?.path.clone();
    Ok((id, path))
}

fn list(args: &ListDatasetsArgs, out: &Out) -> Result<()> {
    let start = match &args.folder {
        Some(folder) => folder.clone(),
        None => PathBuf::from("."),
    };
    let start = start
        .canonicalize()
        .map_err(|_| Trouble::missing(format!("không thấy thư mục {}", start.display())))?;
    let Some(root) = start.ancestors().find(|dir| Workspace::is_workspace(dir)) else {
        let said = format!("{} không nằm trong workspace nào", start.display());
        return Err(Trouble::missing(said).into());
    };
    let space = Workspace::open(root)?;
    let mut all = vec![];
    for entry in space.datasets().iter().filter_map(|id| space.get(id).ok()) {
        let Doc::Dataset(doc) = entry.doc.as_ref() else {
            continue;
        };
        let file = entry.path.strip_prefix(root).unwrap_or(&entry.path);
        all.push(json!({
            "id": entry.id,
            "name": doc.name,
            "file": file.display().to_string(),
            "sources": doc.sources.len(),
            "views": doc.views.len(),
            "error": entry.problem.as_ref().map(|problem| &problem.message),
        }));
    }
    let data = json!({"datasets": all});
    out.done(data, || {
        if all.is_empty() {
            return "Workspace chưa có dataset nào.\n".to_owned();
        }
        let mut rows = vec![
            ["TÊN", "NGUỒN", "VIEW", "FILE", "ID"]
                .map(str::to_owned)
                .to_vec(),
        ];
        rows.extend(all.iter().map(|one| {
            let file = text(&one["file"]);
            let file = match one["error"].as_str() {
                Some(problem) => format!("{file} (hỏng: {problem})"),
                None => file,
            };
            vec![
                text(&one["name"]),
                text(&one["sources"]),
                text(&one["views"]),
                file,
                text(&one["id"]),
            ]
        }));
        table(&rows)
    })
}

fn get(args: &GetDatasetArgs, shelf: &Shelf, out: &Out) -> Result<()> {
    let found = find(&args.dataset, None)?;
    let sources: Vec<Value> = found
        .doc
        .sources
        .iter()
        .map(|source| about(shelf, &found, source, args.no_load))
        .collect();
    let views: Vec<Value> = found
        .doc
        .views
        .iter()
        .map(|view| json!({"id": view.id, "name": view.name, "query": view.query}))
        .collect();
    let file = found.path.display().to_string();
    let data = json!({
        "id": found.id,
        "name": found.doc.name,
        "description": found.doc.description,
        "file": file,
        "sources": sources,
        "views": views,
    });
    out.done(data, || {
        let mut said = format!("{}  ({file})\n", found.doc.name);
        if !found.doc.description.is_empty() {
            said += &format!("{}\n", found.doc.description);
        }
        for source in &sources {
            said += &format!(
                "\nNguồn {}: {}\n",
                text(&source["name"]),
                text(&source["path"])
            );
            if let Some(problem) = source["error"].as_str() {
                said += &format!("  lỗi: {problem}\n");
                continue;
            }
            let Some(columns) = source["columns"].as_array() else {
                said += "  chưa nạp\n";
                continue;
            };
            said += &format!("  {} dòng\n", text(&source["rows"]));
            for column in columns {
                said += &format!(
                    "  - {} ({})\n",
                    text(&column["name"]),
                    text(&column["kind"])
                );
            }
        }
        for view in &views {
            said += &format!("\nView {}:\n", text(&view["name"]));
            for line in text(&view["query"]).lines() {
                said += &format!("  {line}\n");
            }
        }
        said
    })
}

fn about(shelf: &Shelf, found: &Found, source: &SourceDoc, no_load: bool) -> Value {
    let loaded = if no_load {
        let files = Files {
            root: &found.root,
            outside: &|_| true,
        };
        files
            .open(&source.path)
            .map(|file| shelf.cache().cached(&file, &source.read))
    } else {
        load(shelf, &found.root, source).map(Some)
    };
    let mut said = json!({"id": source.id, "name": source.name, "path": source.path});
    match loaded {
        Ok(Some(loaded)) => {
            said["columns"] = json!(loaded.columns);
            said["rows"] = loaded.rows.into();
            said["ragged"] = loaded.ragged.into();
        }
        Ok(None) => {}
        Err(trouble) => said["error"] = trouble.message.into(),
    }
    said
}

fn delete(args: &DeleteDatasetArgs, out: &Out) -> Result<()> {
    let found = find(&args.dataset, None)?;
    let name = &found.doc.name;
    let file = found.path.display().to_string();
    if !args.yes
        && !confirmed(&format!(
            "Xóa hẳn dataset {name} ({file})? File dữ liệu được giữ nguyên. Gõ c để xóa [c/K]: "
        ))?
    {
        return Err(Trouble::stopped().into());
    }
    fs::remove_file(&found.path).with_context(|| format!("không xóa được {file}"))?;
    out.done(json!({"id": found.id, "name": name, "file": file}), || {
        format!("Đã xóa dataset {name}. File dữ liệu được giữ nguyên.\n")
    })
}

fn confirmed(question: &str) -> Result<bool> {
    if !io::stdin().is_terminal() {
        let said = "không có người ở terminal để xác nhận, thêm -y để xóa";
        return Err(Trouble::refused(said).into());
    }
    let mut err = io::stderr();
    let _ = write!(err, "{}", clean(question));
    let _ = err.flush();
    let mut answer = String::new();
    io::stdin()
        .read_line(&mut answer)
        .context("không đọc được câu trả lời")?;
    Ok(matches!(
        answer.trim().to_lowercase().as_str(),
        "c" | "có" | "y"
    ))
}

/// Một giá trị JSON như người đọc: chuỗi thì không kèm nháy.
pub(super) fn text(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_owned)
}

/// Bảng chữ, cột cuối không đệm khoảng trắng.
pub(super) fn table(rows: &[Vec<String>]) -> String {
    let mut widths = vec![];
    for row in rows {
        widen(&mut widths, row);
    }
    rows.iter().map(|row| line(&widths, row)).collect()
}

pub(super) fn widen(widths: &mut Vec<usize>, row: &[String]) {
    widths.resize(widths.len().max(row.len()), 0);
    for (width, cell) in widths.iter_mut().zip(row) {
        *width = (*width).max(cell.chars().count());
    }
}

pub(super) fn line(widths: &[usize], row: &[String]) -> String {
    let mut said = String::new();
    for (width, cell) in widths.iter().zip(row) {
        said += &format!("{cell:width$}  ");
    }
    said.truncate(said.trim_end().len());
    said.push('\n');
    said
}

/// Đường dẫn có khoảng trắng thì chép lại vào terminal phải có nháy.
fn quoted(path: &str) -> String {
    if path.contains(char::is_whitespace) {
        format!("\"{path}\"")
    } else {
        path.to_owned()
    }
}
