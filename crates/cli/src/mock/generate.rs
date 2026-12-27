//! `s1post mock generate`: sinh mock JavaScript, hoặc sinh lại tại chỗ.

use std::{
    env, fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, anyhow, bail};
use s1post_mock::{
    DATASET_GONE, Fetched, Freshness, Made, add_code_mock, apply_made, dataset_of, dataset_tables,
    freshness, from_source, is_link, running, source_path, stored_path,
};
use s1post_model::Collection;
use s1post_store::{
    Doc, MockAnswers, MockDoc, MockFrom, MockMode, MockSourceKind, Workspace, dataset_file,
};
use serde_json::{Value, json};

use super::{
    find,
    manage::{Declined, report},
    say,
};
use crate::{
    args::{GenerateArgs, GenerateMode, NetworkArgs},
    dataset::Shelf,
    load::Loader,
    network, workspace,
};

/// Workspace để đọc nguồn và ghi mock. Không đứng trong workspace nào thì là một workspace tạm.
struct Desk {
    space: Workspace,
    /// Thư mục tạm, xóa khi xong.
    scratch: Option<PathBuf>,
}

impl Drop for Desk {
    fn drop(&mut self) {
        if let Some(scratch) = &self.scratch {
            let _ = fs::remove_dir_all(scratch);
        }
    }
}

fn scratch() -> Result<Desk> {
    let root = env::temp_dir().join(format!("s1post-mock-{}", running::new_token()));
    let space = Workspace::create(&root, "Sinh mock")?;
    Ok(Desk {
        space,
        scratch: Some(root),
    })
}

fn desk() -> Result<Desk> {
    let here = env::current_dir()?;
    match workspace::root_of(&here) {
        Some(root) => Ok(Desk {
            space: Workspace::open(root).with_context(|| root.display().to_string())?,
            scratch: None,
        }),
        None => scratch(),
    }
}

async fn loader() -> Result<Loader> {
    Ok(Loader::new(network::client(&NetworkArgs::default())?, true))
}

fn extension(path: &Path) -> String {
    let end = path.extension().unwrap_or_default();
    end.to_string_lossy().to_ascii_lowercase()
}

/// File `.json` là collection Postman, đặc tả hay một bảng dữ liệu.
fn json_kind(path: &Path) -> Result<MockSourceKind> {
    let text = fs::read(path).with_context(|| path.display().to_string())?;
    let value: Value = serde_json::from_slice(&text).with_context(|| path.display().to_string())?;
    if value.get("openapi").is_some() || value.get("swagger").is_some() {
        return Ok(MockSourceKind::Spec);
    }
    if value.get("info").is_some() && Collection::parse(&text).is_ok() {
        return Ok(MockSourceKind::Collection);
    }
    Ok(MockSourceKind::Rows)
}

/// Request, folder hay file mô tả mà `path` chỉ tới, khi đó là một collection của workspace.
fn collection_at(space: &Workspace, path: &Path) -> Option<String> {
    let path = path.canonicalize().ok()?;
    let found = space.collections().iter().find(|id| {
        space.get(id).is_ok_and(|entry| {
            let own = entry.path.canonicalize().ok();
            own.as_deref() == Some(&path) || own.as_deref().and_then(Path::parent) == Some(&path)
        })
    });
    found.cloned()
}

fn collection_named(space: &Workspace, wanted: &str) -> Option<String> {
    let all = space.collections();
    let by_id = all.iter().find(|id| *id == wanted);
    let by_name = || {
        let name = |id: &&String| space.get(id).is_ok_and(|one| one.doc.name() == wanted);
        let mut named = all.iter().filter(name);
        named.next().filter(|_| named.next().is_none())
    };
    by_id.or_else(by_name).cloned()
}

/// File `.yaml` mô tả một dataset, không phải đặc tả API.
fn is_dataset(path: &Path) -> bool {
    if !matches!(extension(path).as_str(), "yaml" | "yml") {
        return false;
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    name.ends_with(".dataset.yaml")
        || dataset_file(path).is_ok_and(|doc| {
            let is_spec = ["openapi", "swagger"]
                .iter()
                .any(|key| doc.extra.contains_key(*key));
            !is_spec && !doc.sources.is_empty()
        })
}

/// Dataset của workspace thì ghi ID, đổi tên hay chuyển chỗ vẫn tìm được.
fn dataset_ref(space: &Workspace, path: &Path) -> String {
    let real = path.canonicalize().ok();
    let listed = space.datasets().iter().find(|id| {
        space
            .get(id)
            .is_ok_and(|entry| entry.path.canonicalize().ok() == real)
    });
    listed
        .cloned()
        .unwrap_or_else(|| stored_path(space.root(), path))
}

/// Loại nguồn và chữ ghi vào `from.ref`.
fn detect(space: &Workspace, sources: &[String]) -> Result<(MockSourceKind, String)> {
    let here = env::current_dir()?;
    let file = |text: &str| {
        let path = source_path(&here, text);
        path.is_file().then_some(path)
    };
    let stored = |path: &Path| stored_path(space.root(), path);
    let [one] = sources else {
        if sources.is_empty() {
            return Ok((MockSourceKind::Sample, String::new()));
        }
        let tables = sources.iter().map(|text| {
            let path = file(text).with_context(|| format!("{text}: không thấy file này"))?;
            if !matches!(extension(&path).as_str(), "csv" | "json") {
                bail!("{text}: nhiều nguồn thì chỉ nhận file CSV hoặc JSON");
            }
            Ok(stored(&path))
        });
        let tables: Vec<String> = tables.collect::<Result<_>>()?;
        return Ok((MockSourceKind::Rows, tables.join("\n")));
    };
    if is_link(one) {
        return Ok((MockSourceKind::Spec, one.clone()));
    }
    if let Some(path) = file(one)
        && is_dataset(&path)
    {
        return Ok((MockSourceKind::Dataset, dataset_ref(space, &path)));
    }
    if let Some(id) = collection_at(space, &source_path(&here, one)) {
        return Ok((MockSourceKind::Collection, id));
    }
    if let Some(path) = file(one) {
        let kind = match extension(&path).as_str() {
            "csv" => MockSourceKind::Rows,
            "json" => json_kind(&path)?,
            _ => MockSourceKind::Spec,
        };
        return Ok((kind, stored(&path)));
    }
    if let Some(id) = collection_named(space, one) {
        return Ok((MockSourceKind::Collection, id));
    }
    let pick = dataset_of(space, one, &|_| true)
        .map_err(refused)?
        .with_context(|| format!("{one}: không thấy file, collection hay dataset tên này"))?;
    let datasets = space.datasets();
    // Gõ ID thì giữ đúng ID đó, vì hai dataset có thể trùng tên.
    let named = |id: &&String| {
        space
            .get(id)
            .is_ok_and(|entry| entry.doc.name() == pick.name)
    };
    let listed = datasets
        .iter()
        .find(|id| *id == one)
        .or_else(|| datasets.iter().find(named));
    Ok((
        MockSourceKind::Dataset,
        listed.cloned().unwrap_or_else(|| one.clone()),
    ))
}

/// `typed` là nguồn vừa gõ trên dòng lệnh: người gõ tự chịu file mình chỉ tới. Nguồn ghi trong mock
/// thì không, vì mock có thể đến từ repo của người khác.
async fn made(space: &Workspace, from: &MockFrom, typed: bool, outside: bool) -> Result<Made> {
    let may_read = move |_: &Path| typed || outside;
    let fetched = match from.kind {
        MockSourceKind::Spec if is_link(&from.source) => {
            Fetched::Document(loader().await?.bytes(&from.source).await?)
        }
        MockSourceKind::Dataset => {
            let pick = dataset_of(space, &from.source, &may_read)
                .map_err(refused)?
                .with_context(|| DATASET_GONE)?;
            let shelf = Shelf::new();
            // Nguồn của dataset theo đúng luật của `s1post run`.
            let tables = dataset_tables(&pick, &shelf.cache(), &|_| outside).map_err(refused)?;
            Fetched::Tables {
                name: pick.name,
                tables,
            }
        }
        _ => Fetched::Nothing,
    };
    from_source(space, from, &fetched, &may_read).map_err(refused)
}

fn refused(message: String) -> anyhow::Error {
    if message.contains("nằm ngoài workspace") {
        return anyhow!("{message}. Thêm --allow-outside-files nếu đó là file của bạn");
    }
    anyhow!(message)
}

/// Mock đã sinh, để báo lại.
struct Written {
    id: String,
    home: PathBuf,
    doc: MockDoc,
    updated: bool,
}

fn home_of(space: &Workspace, id: &str) -> Result<(PathBuf, MockDoc)> {
    let entry = space.get(id)?;
    let home = entry.path.parent().context("mock không có thư mục")?;
    match entry.doc.as_ref() {
        Doc::Mock(doc) if entry.problem.is_none() => Ok((home.to_owned(), (**doc).clone())),
        _ => bail!("file của mock đang hỏng nên chưa sửa được"),
    }
}

fn save(space: &mut Workspace, id: &str, doc: MockDoc) -> Result<()> {
    space.save(id, Doc::Mock(Box::new(doc)), None)?;
    Ok(())
}

async fn update(
    space: &mut Workspace,
    wanted: &str,
    force: bool,
    outside: bool,
) -> Result<Written> {
    let id = find(space, wanted)?;
    let (_, mut doc) = home_of(space, &id)?;
    let name = doc.name.clone();
    let Some(from) = doc
        .from
        .clone()
        .filter(|_| doc.answers == MockAnswers::Code)
    else {
        bail!("mock \"{name}\" không được sinh từ nguồn nào nên không có gì để sinh lại");
    };
    let made = made(space, &from, false, outside).await?;
    let updated = match freshness(&doc, &made) {
        _ if force => true,
        Freshness::Current => false,
        Freshness::Untouched => true,
        Freshness::Edited => {
            let message = format!(
                "code của mock \"{name}\" đã sửa tay. Thêm --force nếu muốn ghi đè phần đã sửa"
            );
            return Err(Declined(message).into());
        }
    };
    if updated {
        apply_made(&mut doc, &made);
        save(space, &id, doc)?;
    }
    let (home, doc) = home_of(space, &id)?;
    Ok(Written {
        id,
        home,
        doc,
        updated,
    })
}

fn same_name(space: &Workspace, name: &str) -> Option<String> {
    let mocks = space.mocks().iter();
    let mut named = mocks.filter(|id| space.get(id).is_ok_and(|one| one.doc.name() == name));
    named.next().cloned()
}

/// Ghi mock vào `mocks/` của workspace.
fn put_here(
    space: &mut Workspace,
    made: &Made,
    from: MockFrom,
    args: &GenerateArgs,
) -> Result<Written> {
    let existing = same_name(space, &made.name);
    let id = match existing {
        Some(id) if args.force => {
            let (_, mut doc) = home_of(space, &id)?;
            doc.answers = MockAnswers::Code;
            doc.collection = Some(from.source.clone()).filter(|source| space.get(source).is_ok());
            doc.from = Some(from);
            apply_made(&mut doc, made);
            // Mock cũ trả lời bằng ví dụ thì kịch bản nào cũng cần code.
            for scenario in &mut doc.scenarios {
                scenario.code.get_or_insert_with(|| made.main.clone());
            }
            save(space, &id, doc)?;
            id
        }
        Some(_) => {
            let name = &made.name;
            let message = format!(
                "đã có mock tên \"{name}\". Sinh lại nó bằng --update \"{name}\", hoặc thêm --force"
            );
            return Err(Declined(message).into());
        }
        None => add_code_mock(space, made, Some(from), None)?,
    };
    if let Some(port) = args.port {
        let (_, mut doc) = home_of(space, &id)?;
        doc.port = port;
        save(space, &id, doc)?;
    }
    let (home, doc) = home_of(space, &id)?;
    Ok(Written {
        id,
        home,
        doc,
        updated: false,
    })
}

fn copy_folder(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// Ghi thư mục của mock vào `output`.
fn put_out(made: &Made, from: MockFrom, output: &Path, args: &GenerateArgs) -> Result<Written> {
    let mut desk = scratch()?;
    let id = add_code_mock(&mut desk.space, made, Some(from), None)?;
    if let Some(port) = args.port {
        let (_, mut doc) = home_of(&desk.space, &id)?;
        doc.port = port;
        save(&mut desk.space, &id, doc)?;
    }
    let (built, doc) = home_of(&desk.space, &id)?;
    let folder = built.file_name().context("mock không có thư mục")?;
    let home = output.join(folder);
    if home.exists() {
        if !args.force {
            let message = format!("{} đã có. Thêm --force để ghi đè", home.display());
            return Err(Declined(message).into());
        }
        fs::remove_dir_all(&home).with_context(|| home.display().to_string())?;
    }
    copy_folder(&built, &home).with_context(|| home.display().to_string())?;
    Ok(Written {
        id,
        home,
        doc,
        updated: false,
    })
}

async fn work(args: &GenerateArgs) -> Result<()> {
    let mut desk = desk()?;
    let written = if let Some(wanted) = &args.update {
        if desk.scratch.is_some() {
            bail!("--update cần đứng trong workspace của mock đó");
        }
        update(
            &mut desk.space,
            wanted,
            args.force,
            args.allow_outside_files,
        )
        .await?
    } else {
        if args.output.is_none() && desk.scratch.is_some() {
            bail!("đứng trong workspace của s1post, hoặc ghi ra thư mục khác bằng --output");
        }
        let (kind, mut source) = detect(&desk.space, &args.sources)?;
        // Mock nằm ngoài workspace thì đường dẫn tương đối không còn nghĩa.
        let has_files = [
            MockSourceKind::Rows,
            MockSourceKind::Spec,
            MockSourceKind::Dataset,
        ];
        if args.output.is_some() && has_files.contains(&kind) {
            let lines = source.lines().map(|line| {
                if is_link(line) || !source_path(desk.space.root(), line).is_file() {
                    line.to_owned()
                } else {
                    let path = source_path(desk.space.root(), line);
                    path.canonicalize()
                        .unwrap_or(path)
                        .to_string_lossy()
                        .into_owned()
                }
            });
            source = lines.collect::<Vec<_>>().join("\n");
        }
        let mode = match (kind, args.mode) {
            (MockSourceKind::Rows | MockSourceKind::Sample | MockSourceKind::Dataset, _) => {
                MockMode::Stateful
            }
            (_, Some(GenerateMode::Stateful)) => MockMode::Stateful,
            _ => MockMode::Static,
        };
        let from = MockFrom {
            kind,
            source,
            mode,
            sync: args.sync && kind != MockSourceKind::Sample,
            ..MockFrom::default()
        };
        let mut made = made(&desk.space, &from, true, args.allow_outside_files).await?;
        if let Some(name) = &args.name {
            name.clone_into(&mut made.name);
        }
        match &args.output {
            None => put_here(&mut desk.space, &made, from, args)?,
            Some(output) => put_out(&made, from, output, args)?,
        }
    };
    let Written {
        id,
        home,
        doc,
        updated,
    } = written;
    let name = &doc.name;
    if args.json {
        let from = doc.from.as_ref();
        say(&json!({
            "id": id,
            "name": name,
            "path": home,
            "port": doc.port,
            "mode": from.map(|from| from.mode),
            "source": from.map(|from| &from.source),
            "updated": updated,
        })
        .to_string());
        return Ok(());
    }
    let shown = home.display();
    match (&args.update, updated) {
        (Some(_), true) => say(&format!("Đã sinh lại mock «{name}» ở {shown}")),
        (Some(_), false) => say(&format!(
            "Nguồn của mock «{name}» không đổi, giữ nguyên code"
        )),
        (None, _) => {
            say(&format!("Đã sinh mock «{name}» ở {shown}"));
            let target = match &args.output {
                Some(_) => format!("\"{shown}\""),
                None => format!("\"{name}\""),
            };
            say(&format!("Chạy: s1post mock run {target}"));
        }
    }
    Ok(())
}

pub async fn generate(args: GenerateArgs) -> Result<u8> {
    report(args.json, work(&args).await)
}
