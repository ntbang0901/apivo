//! Lệnh `s1post mock`, và mock dùng cho `s1post run --use-mock`.

mod generate;
mod logs;
pub mod loose;
mod manage;
mod stop;

use std::{
    collections::HashMap,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

pub use generate::generate;
pub use logs::log;
pub use manage::{get, list};
pub use stop::{delete, stop};

use anyhow::{Context, Result, bail};
use s1post_core::{Scope, Scopes, Variable};
use s1post_mock::{CallRecord, Live, Mask, Options, Plan, PortChoice, Watcher};
use s1post_model::{Encoding, UrlDef};
use s1post_runner::{Datasets, Detour, Redactor};
use s1post_store::{GLOBALS, RunMock, Workspace, collection_to_model};

use crate::{
    args::{MockRunArgs, NetworkArgs, RunArgs, VariableArgs},
    dataset::{self, Shelf},
    load::{self, Loader},
    manage::space::root_from,
    network,
    serving::{self, Serving, Source},
    workspace,
};

/// Đóng ống, ví dụ nối với `head`, thì vẫn chạy tiếp.
pub fn say(line: &str) {
    let mut out = io::stdout().lock();
    let _ = writeln!(out, "{line}").and_then(|()| out.flush());
}

/// Lần chạy collection không giữ nhật ký của mock.
struct Silent;

impl Watcher for Silent {
    fn record(&self, _: CallRecord) {}
    fn stop_asked(&self) {}
}

impl Mask for Silent {
    fn field(&self, _: &str, value: &str) -> String {
        value.to_owned()
    }

    fn url(&self, url: &str) -> String {
        url.to_owned()
    }

    fn body(&self, text: &str) -> String {
        text.to_owned()
    }
}

struct Up {
    url: String,
    name: String,
    live: Live,
}

/// Những mock chạy riêng cho một lần `s1post run`, tắt khi lệnh xong.
#[derive(Default)]
pub struct ForRun(Vec<Up>);

impl ForRun {
    /// Mock được tìm trong workspace của collection đầu tiên, không thì của thư mục hiện tại.
    pub async fn start(args: &RunArgs, loader: &Loader) -> Result<Self> {
        let mut up = Self::default();
        if args.use_mock.is_empty() && args.mocks.is_empty() {
            return Ok(up);
        }
        let first = args
            .collections
            .first()
            .and_then(|path| path.canonicalize().ok());
        let here = std::env::current_dir()?;
        let root = first
            .as_deref()
            .and_then(workspace::root_of)
            .map(Path::to_owned)
            .or_else(|| root_from(&here))
            .context("--use-mock cần chạy trong workspace có mock đó")?;
        let root = root.as_path();
        let space = Workspace::open(root).with_context(|| root.display().to_string())?;
        let typed = args.use_mock.iter().map(|text| wanted(&space, text));
        let mut mocks = typed.collect::<Result<Vec<_>>>()?;
        // Cờ gõ thêm thắng địa chỉ cùng tên của cách chạy đã lưu.
        for saved in &args.mocks {
            if !mocks.iter().any(|one| one.url == saved.url) {
                mocks.push(saved.clone());
            }
        }
        // Mẫu trả lời dùng môi trường của chính mock, giống khi mock chạy trong app.
        let variables = VariableArgs {
            environment: vec![],
            ..args.variables.clone()
        };
        let datasets = datasets(
            &args.variables,
            Path::new(root),
            args.network.allow_outside_files,
        )?;
        for one in mocks {
            let (scopes, _) = scopes(&space, &one.mock, &variables, loader).await?;
            let plan = Plan::read(&space, &one.mock, &scopes)?;
            let name = plan.name.clone();
            if !one.scenario.is_empty() && !plan.has_scenario(&one.scenario) {
                bail!("mock \"{name}\" không có kịch bản \"{}\"", one.scenario);
            }
            let options = Options {
                run: 0,
                lan: false,
                token: s1post_mock::running::new_token(),
                datasets: Some(datasets.clone()),
            };
            let silent = std::sync::Arc::new(Silent);
            let live = Live::start(plan, PortChoice::Any, options, silent.clone(), silent)
                .await
                .context("không mở được cổng cho mock")?;
            if !one.scenario.is_empty() {
                live.use_scenario(&one.scenario, None);
            }
            up.0.push(Up {
                url: one.url,
                name,
                live,
            });
        }
        Ok(up)
    }

    pub fn detours(&self, scopes: &Scopes) -> Result<Vec<Detour>> {
        let each = self.0.iter();
        each.map(|up| detour(&up.url, &up.name, up.live.port(), scopes))
            .collect()
    }
}

/// `pm.datasets` của mock: các file đưa bằng `--dataset`, không có thì dataset của workspace `root`.
fn datasets(
    variables: &VariableArgs,
    root: &Path,
    allow_outside_files: bool,
) -> Result<Arc<dyn Datasets>> {
    let scripted = dataset::for_scripts(dataset::ForScripts {
        files: &variables.dataset,
        near: Some(root),
        near_first: true,
        allow_outside_files,
        named: HashMap::new(),
        shelf: &Shelf::new(),
    })?;
    Ok(scripted.datasets)
}

/// Bắt đầu nghe và trả lời cho tới khi bị dừng.
pub async fn run(args: MockRunArgs) -> Result<u8> {
    // Chỉ tới một file code của mock thì chạy cả mock đó.
    let mut typed = Path::new(&args.mock);
    if typed.extension().is_some_and(|end| end == "js")
        && let Some(folder) = typed.parent().filter(|dir| dir.join("mock.yaml").is_file())
    {
        typed = folder;
    }
    let loose = loose::detect(typed);
    let (root, mock, loose) = match loose {
        Some(mut loose) => {
            let mock = loose.load()?;
            (loose.root().to_owned(), mock, Some(loose))
        }
        None => {
            let (root, mock) = locate(&typed.to_string_lossy())?;
            (root, mock, None)
        }
    };
    let port = match args.port.as_deref() {
        None => None,
        Some("auto") => Some(PortChoice::Any),
        Some(text) => match text.parse::<u16>() {
            Ok(port) if port > 0 => Some(PortChoice::Exact(port)),
            _ => bail!("--port nhận một số từ 1 tới 65535, hoặc auto"),
        },
    };
    let network = NetworkArgs::default();
    let loader = Loader::new(network::client(&network)?, true);
    let scenario = args.scenario.clone();
    let datasets = datasets(&args.variables, &root, args.allow_outside_files)?;
    let source = Source::read(root, mock, &args.variables, &loader, scenario, loose).await?;
    serving::serve(Serving {
        source,
        port,
        lan: args.lan,
        output: args.output,
        verbose: args.verbose,
        history: !args.no_history,
        datasets,
    })
    .await
}

/// `text` là thư mục của mock, file `mock.yaml`, hoặc tên hay ID trong workspace chứa thư mục hiện tại.
fn locate(text: &str) -> Result<(PathBuf, String)> {
    let path = Path::new(text);
    if path.exists() {
        let place = path.canonicalize()?;
        let root = workspace::root_of(&place)
            .with_context(|| format!("{text}: không nằm trong workspace của s1post"))?;
        let space = Workspace::open(root).with_context(|| text.to_owned())?;
        let is_here = |id: &&String| {
            space.get(id).is_ok_and(|entry| {
                entry.path == place || entry.path.parent() == Some(place.as_path())
            })
        };
        let id = space.mocks().iter().find(is_here);
        let id = id.with_context(|| format!("{text}: không phải mock"))?;
        return Ok((root.to_owned(), id.clone()));
    }
    let here = std::env::current_dir()?;
    let Some(root) = root_from(&here) else {
        bail!("{text}: không thấy file này. Gọi mock bằng tên thì đứng trong workspace của nó");
    };
    let root = root.as_path();
    let space = Workspace::open(root).with_context(|| root.display().to_string())?;
    Ok((root.to_owned(), find(&space, text)?))
}

/// Mock theo ID hoặc tên.
pub fn find(space: &Workspace, wanted: &str) -> Result<String> {
    let mocks = space.mocks();
    if let Some(id) = mocks.iter().find(|id| *id == wanted) {
        return Ok(id.clone());
    }
    let name = |id: &String| space.get(id).map(|entry| entry.doc.name().to_owned());
    let named: Vec<&String> = mocks
        .iter()
        .filter(|id| name(id).is_ok_and(|name| name == wanted))
        .collect();
    match named[..] {
        [one] => Ok(one.clone()),
        [] => {
            let all: Vec<String> = mocks.iter().filter_map(|id| name(id).ok()).collect();
            if all.is_empty() {
                bail!("workspace này chưa có mock nào");
            }
            bail!("không có mock \"{wanted}\", chỉ có: {}", all.join(", "))
        }
        _ => bail!("có nhiều mock tên \"{wanted}\", hãy đưa đường dẫn thư mục của một cái"),
    }
}

/// Biến mà mẫu trả lời được dùng, và bộ che cho những gì in ra.
pub async fn scopes(
    space: &Workspace,
    mock: &str,
    variables: &VariableArgs,
    loader: &Loader,
) -> Result<(Scopes, Redactor)> {
    let doc = Plan::doc(space, mock)?;
    let mut files = variables.environment.clone();
    if files.is_empty()
        && let Some(id) = &doc.environment
        && let Ok(entry) = space.get(id)
    {
        files.push(entry.path.clone());
    }
    let mut environments = vec![];
    for path in &files {
        environments.push(loader.scope(path).await?);
    }
    let mut environment = load::merge(environments);
    let own = space.get(GLOBALS).ok().map(|entry| entry.path.clone());
    let globals = variables.globals.clone();
    let mut globals = match globals.or_else(|| own.filter(|path| path.is_file())) {
        Some(path) => loader.scope(&path).await?,
        None => Scope::default(),
    };
    let typed = [
        (&mut environment, &variables.env_var),
        (&mut globals, &variables.global_var),
    ];
    for (scope, pairs) in typed {
        for (name, value) in pairs {
            load::put(scope, Variable::new(name, value.as_str()));
        }
    }
    let collection = doc.collection.as_deref();
    let collection = collection.and_then(|id| space.tree(id).ok());
    let collection = Scope {
        values: collection.map_or_else(Vec::new, |tree| collection_to_model(&tree).variables),
        ..Scope::default()
    };
    let scopes = Scopes {
        environment,
        collection,
        globals,
        ..Scopes::default()
    };
    let mut redactor = Redactor::new();
    redactor.learn(&scopes);
    Ok((scopes, redactor))
}

/// Giá trị của cờ `--use-mock`: `"<địa chỉ gốc> <mock> [kịch bản]"`.
pub fn wanted(space: &Workspace, text: &str) -> Result<RunMock> {
    let strip = |part: &str| part.trim().trim_start_matches("mock:").to_owned();
    let text = text.trim();
    // Tên biến cũng có thể chứa khoảng trắng.
    let mut depth = 0_i32;
    let gap = text.find(|letter: char| {
        depth += i32::from(letter == '{') - i32::from(letter == '}');
        depth <= 0 && letter.is_whitespace()
    });
    let Some((url, rest)) = gap.map(|at| text.split_at(at)) else {
        bail!("--use-mock cần địa chỉ gốc rồi tên mock, ví dụ \"{{{{baseUrl}}}} Đơn hàng\"");
    };
    let rest = strip(rest);
    let (mock, scenario) = match find(space, &rest) {
        Ok(mock) => (mock, String::new()),
        Err(error) => match rest.rsplit_once(char::is_whitespace) {
            Some((name, scenario)) => (find(space, &strip(name))?, scenario.to_owned()),
            None => return Err(error),
        },
    };
    Ok(RunMock {
        url: strip(url),
        mock,
        scenario,
    })
}

/// Địa chỉ gốc viết bằng biến được hiểu theo biến của collection đang chạy.
pub fn detour(url: &str, name: &str, port: u16, scopes: &Scopes) -> Result<Detour> {
    let lookup = |name: &str| scopes.get(name).map(s1post_core::value_in_request);
    let mut missing = vec![];
    let text = s1post_model::substitute(url, &lookup, &mut missing);
    if let Some(name) = missing.first() {
        bail!("biến {name} trong địa chỉ \"{url}\" chưa có giá trị");
    }
    let wire = UrlDef::parse(&text)
        .to_wire(Encoding::Standard)
        .with_context(|| format!("địa chỉ \"{url}\" không đọc được"))?;
    Ok(Detour {
        tls: wire.is_tls(),
        port: wire.effective_port(),
        base: wire.path.trim_end_matches('/').to_owned(),
        host: wire.host,
        to: ([127, 0, 0, 1], port).into(),
        name: name.to_owned(),
    })
}
