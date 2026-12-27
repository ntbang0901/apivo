//! Đọc thẳng collection và environment từ thư mục workspace của app.

use std::{collections::HashSet, env, path::Path, sync::Arc, time::Duration};

use anyhow::{Context, Result, bail};
use s1post_core::Scope;
use s1post_model::Collection;
use s1post_runner::{Selection, items, places};
use s1post_shared::values::Layer;
use s1post_store::{
    Doc, Entry, GLOBALS, Kind, RunBeyond, RunConfig, RunStop, Tree, Workspace, collection_to_model,
    passed_over, picks, scope_from_environment,
};

use crate::{
    args::{Bail, RowsEnd, RunArgs},
    load, local,
    manage::{find, space::root_from},
};

/// Một collection cùng phần của nó sẽ chạy.
pub struct Course {
    pub collection: Collection,
    pub selection: Selection,
    /// ID của những request chạy được cùng lúc với request đứng cạnh.
    pub together: Vec<String>,
    /// Điều người chạy nên biết về phần không chạy.
    pub notes: Vec<String>,
    /// Workspace chứa collection, để tới được request ở collection khác.
    pub space: Option<Arc<Workspace>>,
}

/// Tìm các collection nằm trong workspace, và điền vào `args` những gì cách chạy đã lưu chọn sẵn mà
/// người dùng không gõ. Đường dẫn nào không thuộc workspace thì để trống chỗ của nó.
pub fn prepare(args: &mut RunArgs) -> Result<Vec<Option<Course>>> {
    named_collections(args)?;
    let mut found = vec![];
    for path in &args.collections {
        found.push(open(path, args.run.as_deref())?);
    }
    let picky = args.run.is_some() || !args.tag.is_empty() || !args.skip_tag.is_empty();
    if picky && let Some(at) = found.iter().position(Option::is_none) {
        bail!(
            "{}: --run, --tag và --skip-tag chỉ dùng được với collection nằm trong workspace của s1post",
            args.collections[at].display()
        );
    }
    let mut config = RunConfig::default();
    if let Some(name) = &args.run {
        let [Some((space, tree))] = &found[..] else {
            bail!("--run chỉ dùng được khi chạy một collection");
        };
        config = saved(tree, name)?;
        fill(args, &config, space)?;
    }
    for (space, _) in found.iter().flatten() {
        named_environments(args, space)?;
        args.network
            .working_dir
            .get_or_insert_with(|| space.root().to_owned());
        let globals = space.get(GLOBALS).ok().map(|entry| &entry.path);
        if args.variables.globals.is_none() {
            args.variables.globals = globals.filter(|path| path.is_file()).cloned();
        }
    }
    if !args.tag.is_empty() || !args.skip_tag.is_empty() {
        config.tags = args.tag.clone();
        config.skip_tags = args.skip_tag.clone();
    }
    let course = |chosen: Option<(Workspace, Tree)>| match chosen {
        Some((space, tree)) => course(args, space, &tree, &config).map(Some),
        None => Ok(None),
    };
    let mut courses: Vec<Option<Course>> = found.into_iter().map(course).collect::<Result<_>>()?;
    for course in courses.iter_mut().flatten() {
        args.notes.append(&mut course.notes);
    }
    Ok(courses)
}

/// Tên hay ID của collection trong workspace chứa thư mục hiện tại thì đổi thành file của nó.
fn named_collections(args: &mut RunArgs) -> Result<()> {
    let mut near = None;
    for typed in &mut args.collections {
        let key = typed.to_string_lossy();
        if key == "-" || key.contains("://") || typed.exists() {
            continue;
        }
        let space = match &near {
            Some(space) => space,
            None => {
                let here = env::current_dir().context("không biết đang đứng ở thư mục nào")?;
                let Some(root) = root_from(&here) else {
                    return Ok(());
                };
                near.insert(Workspace::open(&root).with_context(|| root.display().to_string())?)
            }
        };
        let what = "file hay collection";
        let path = find::item(space, &key, &[Kind::Collection], what)?
            .path
            .clone();
        *typed = path;
    }
    Ok(())
}

/// `path` là thư mục của collection, file mô tả của nó, hoặc chính workspace.
fn open(path: &Path, run: Option<&str>) -> Result<Option<(Workspace, Tree)>> {
    let place = path.canonicalize().unwrap_or_else(|_| path.to_owned());
    let is_yaml = is_yaml(&place);
    if !place.is_dir() && !is_yaml {
        return Ok(None);
    }
    let Some(root) = root_of(&place) else {
        bail!(
            "{}: không phải collection hay workspace của s1post",
            path.display()
        );
    };
    let space = Workspace::open(root).with_context(|| path.display().to_string())?;
    let entries = space
        .collections()
        .iter()
        .filter_map(|id| space.get(id).ok());
    let mut entries: Vec<&Entry> = entries.collect();
    if place != root {
        entries.retain(|entry| entry.path == place || entry.path.parent() == Some(&place));
    } else if let Some(name) = run {
        entries.retain(|entry| runs(&entry.doc).iter().any(|run| run.name == name));
    }
    let id = match &entries[..] {
        [one] => match &one.problem {
            Some(problem) => bail!("{}: {}", one.path.display(), problem.message),
            None => one.id.clone(),
        },
        [] => bail!(
            "{}: không phải collection của workspace này",
            path.display()
        ),
        many => {
            let folders = many.iter().filter_map(|entry| entry.path.parent());
            let names: Vec<_> = folders
                .filter_map(|dir| dir.strip_prefix(root).ok())
                .map(|dir| dir.display().to_string())
                .collect();
            bail!(
                "có nhiều collection, hãy ghi rõ một cái: {}",
                names.join(", ")
            );
        }
    };
    let tree = space.tree(&id)?;
    Ok(Some((space, tree)))
}

pub(crate) fn root_of(place: &Path) -> Option<&Path> {
    place.ancestors().find(|dir| Workspace::is_workspace(dir))
}

fn is_yaml(path: &Path) -> bool {
    path.extension()
        .is_some_and(|end| end == "yaml" || end == "yml")
}

fn runs(doc: &Doc) -> &[RunConfig] {
    match doc {
        Doc::Collection(doc) => &doc.runs,
        _ => &[],
    }
}

fn saved(tree: &Tree, name: &str) -> Result<RunConfig> {
    let all = runs(&tree.doc);
    if let Some(config) = all.iter().find(|run| run.name == name) {
        return Ok(config.clone());
    }
    let names: Vec<_> = all.iter().map(|run| format!("\"{}\"", run.name)).collect();
    match names.is_empty() {
        true => bail!("collection \"{}\" chưa lưu cách chạy nào", tree.doc.name()),
        false => bail!("không có cách chạy \"{name}\", chỉ có {}", names.join(", ")),
    }
}

/// Cờ người dùng gõ luôn thắng cách chạy đã lưu.
fn fill(args: &mut RunArgs, config: &RunConfig, space: &Workspace) -> Result<()> {
    let millis = |value: u32| Duration::from_millis(value.into());
    if args.variables.environment.is_empty()
        && let Some(id) = config.environment.as_ref().filter(|id| !id.is_empty())
    {
        let entry = space
            .get(id)
            .context("cách chạy này dùng một environment không còn nữa")?;
        args.variables.environment.push(entry.path.clone());
    }
    if args.iteration_data.is_none() && args.iteration_data_dataset.is_none() {
        if let Some(rows) = &config.rows {
            let entry = space
                .get(&rows.dataset)
                .context("cách chạy này dùng một dataset không còn nữa")?;
            args.iteration_data_dataset = Some(entry.path.display().to_string());
            args.iteration_data_view = Some(rows.view.clone());
            args.iteration_data_param = rows.params.clone();
        } else if !config.data.is_empty() {
            args.iteration_data = Some(space.root().join(&config.data));
        }
    }
    args.when_rows_end = args.when_rows_end.or(Some(match config.beyond {
        RunBeyond::Last => RowsEnd::Last,
        RunBeyond::Loop => RowsEnd::Loop,
        RunBeyond::Stop => RowsEnd::Stop,
    }));
    args.iteration_count = args.iteration_count.or(config.iterations);
    args.threads = args.threads.or(Some(config.threads.max(1)));
    args.share_cookies |= config.threads_share_cookies;
    if args.delay_request.is_zero() {
        args.delay_request = millis(config.delay_ms);
    }
    if config.timeout_ms > 0 {
        args.timeout.get_or_insert(millis(config.timeout_ms));
    }
    if args.bail.is_empty() {
        args.bail.extend(match config.stop {
            RunStop::Never => None,
            RunStop::OnFailure => Some(Bail::Failure),
            RunStop::OnError => Some(Bail::Folder),
        });
    }
    if args.network.retry == 0 {
        args.network.retry = config.retry_times;
        args.network.retry_delay = millis(config.retry_wait_ms);
    }
    args.retry_on_error_status |= config.retry_on_error_status;
    args.mocks.clone_from(&config.mocks);
    Ok(())
}

fn course(args: &RunArgs, space: Workspace, tree: &Tree, config: &RunConfig) -> Result<Course> {
    let collection = with_local_values(&space, tree)?;
    let named = |names: &[String], selection: Selection| -> Result<Vec<String>> {
        if names.is_empty() {
            return Ok(vec![]);
        }
        let places = places(&collection, &selection)?;
        let all = items(&collection);
        let ids = places.iter().filter_map(|&place| all[place].id.clone());
        Ok(ids.collect())
    };
    let folders = named(&args.folder, Selection::Only(args.folder.clone()))?;
    let typed = named(&args.item, Selection::InOrder(args.item.clone()))?;
    let mut wanted: HashSet<&str> = folders.iter().chain(&typed).map(String::as_str).collect();
    if wanted.is_empty() {
        wanted.extend(config.items.iter().map(String::as_str));
    }
    if wanted.is_empty() {
        wanted.insert(&tree.id);
    }
    let passed = passed_over(tree, &wanted, config).into_iter();
    let mut notes: Vec<_> = passed
        .map(|(kind, count)| {
            let title = kind.title();
            format!("Bỏ qua {count} mục {title}, chưa chạy được cả bộ")
        })
        .collect();
    notes.extend(unreadable(&space, &wanted));
    let picked = picks(tree, &wanted, config);
    if picked.is_empty() && !(config.tags.is_empty() && config.skip_tags.is_empty()) {
        bail!("không có request nào mang nhãn đã chọn");
    }
    let together = picked.iter().filter(|pick| pick.beside);
    let together = together.map(|pick| pick.id.clone()).collect();
    let mut ids: Vec<String> = picked.into_iter().map(|pick| pick.id).collect();
    if !typed.is_empty() {
        // Thứ tự người dùng gõ thắng, và một request ghi hai lần thì chạy hai lần.
        ids = typed.into_iter().filter(|id| ids.contains(id)).collect();
    }
    Ok(Course {
        collection,
        selection: Selection::InOrder(ids),
        together,
        notes,
        space: Some(Arc::new(space)),
    })
}

/// File hỏng thì không vào được cây để chạy. Không nói ra thì CI báo đạt khi thiếu request.
fn unreadable(space: &Workspace, wanted: &HashSet<&str>) -> Vec<String> {
    let broken = space.entries().filter_map(|entry| {
        let problem = entry.problem.as_ref()?;
        let line = space.lineage(&entry.id);
        line.iter()
            .any(|above| wanted.contains(above.id.as_str()))
            .then(|| {
                let file = find::relative(space, &entry.path);
                format!(
                    "Không chạy được {file}, file đang hỏng: {}",
                    problem.message
                )
            })
    });
    let mut notes: Vec<_> = broken.collect();
    notes.sort();
    notes
}

/// Collection để chạy, biến của nó đã gồm giá trị riêng của máy này.
pub fn with_local_values(space: &Workspace, tree: &Tree) -> Result<Collection> {
    let mut collection = collection_to_model(tree);
    let own = Layer::read(space, &tree.id);
    if let Some(own) = own
        && let Some(scope) = local::stacked(space, &[own])?
    {
        collection.variables = scope.values;
    }
    Ok(collection)
}

/// File xuất ra từ file của workspace thì không mang giá trị bí mật, vì file gốc cũng không mang.
pub fn is_inside(path: &Path) -> bool {
    let place = path.canonicalize().unwrap_or_else(|_| path.to_owned());
    root_of(&place).is_some()
}

/// `-e` và `-g` ghi tên hay ID thay cho đường dẫn thì đổi thành file trong workspace của collection.
fn named_environments(args: &mut RunArgs, space: &Workspace) -> Result<()> {
    for typed in &mut args.variables.environment {
        if typed.exists() || typed.to_string_lossy().contains("://") {
            continue;
        }
        let key = typed.to_string_lossy();
        let entry = find::item(space, &key, &[Kind::Environment], "environment")?;
        typed.clone_from(&entry.path);
    }
    Ok(())
}

/// Biến của một environment hay của `globals.yaml`, gồm cả biến lấy từ environment khác. `None` là
/// file này không phải của app.
pub fn scope(path: &Path) -> Result<Option<Scope>> {
    if !is_yaml(path) || !path.is_file() {
        return Ok(None);
    }
    let place = path.canonicalize()?;
    let missing = || format!("{}: không phải environment của workspace", path.display());
    let root = root_of(&place).with_context(missing)?;
    let space = Workspace::open(root).with_context(|| path.display().to_string())?;
    let ids = space.environments().iter().map(String::as_str);
    let own = ids
        .chain([GLOBALS])
        .filter_map(|id| space.get(id).ok())
        .find(|entry| entry.path == place)
        .with_context(missing)?;
    if let Some(problem) = &own.problem {
        bail!("{}: {}", path.display(), problem.message);
    }
    let layers = match own.id == GLOBALS {
        true => vec![Layer::globals(&space)],
        false => Layer::environments(&space, &own.id),
    };
    if let Some(scope) = local::stacked(&space, &layers)? {
        return Ok(Some(scope));
    }
    let mut chain: Vec<&Entry> = vec![];
    let mut next = Some(own);
    while let Some(entry) = next {
        // Hai environment lấy biến của nhau thì dừng ở vòng đầu.
        if chain.iter().any(|known| known.id == entry.id) {
            break;
        }
        chain.push(entry);
        next = match entry.doc.as_ref() {
            Doc::Environment(doc) => doc.extends.as_ref().and_then(|id| space.get(id).ok()),
            _ => None,
        };
    }
    let scopes = chain
        .into_iter()
        .rev()
        .filter_map(|entry| match entry.doc.as_ref() {
            Doc::Environment(doc) => Some(scope_from_environment(Some(&entry.id), doc)),
            _ => None,
        });
    Ok(Some(load::merge(scopes)))
}

/// Tên những biến bí mật mà file chỉ nhắc tên, vì giá trị không bao giờ nằm trong file.
pub fn blank_secrets<'a>(scopes: impl IntoIterator<Item = &'a Scope>) -> Vec<String> {
    let scopes: Vec<&Scope> = scopes.into_iter().collect();
    let has_value = |name: &str| {
        let mut values = scopes.iter().filter_map(|scope| scope.get(name));
        values.any(|value| value.as_str() != Some(""))
    };
    let mut names: Vec<String> = vec![];
    for variable in scopes.iter().flat_map(|scope| &scope.values) {
        let is_secret = variable.kind.as_deref() == Some("secret") && !variable.disabled;
        if is_secret && !has_value(&variable.key) && !names.contains(&variable.key) {
            names.push(variable.key.clone());
        }
    }
    names
}
