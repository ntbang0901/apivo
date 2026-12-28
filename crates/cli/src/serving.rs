//! Keeps a mock running on the command line: prints calls, reloads changed files and records history.

use s1post_core::plural;
use std::{
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use anyhow::{Context, Result, bail};
use notify_debouncer_full::{DebounceEventResult, new_debouncer, notify::RecursiveMode};
use s1post_local::{Db, MockCallRow, NewMockRun, WorkspaceRow};
use s1post_mock::{
    CallKind, CallRecord, Live, Mask, MockCounts, Options, Plan, PortChoice, Watcher, running,
};
use s1post_runner::{Datasets, Redactor};
use s1post_store::Workspace;
use serde_json::{Value, json};
use time::{OffsetDateTime, UtcOffset};
use tokio::sync::mpsc;

use crate::{
    args::{MockOutput, VariableArgs},
    interrupt::Interrupts,
    load::Loader,
    machine,
    mock::{self, loose::Loose, say},
    vault,
};

/// The first calls printed at start.
const SHOWN: usize = 8;
/// Wait for a file to finish being written before reading it again.
const SETTLE: Duration = Duration::from_millis(200);

/// Enough to rebuild the plan whenever files change.
pub struct Source {
    root: PathBuf,
    mock: String,
    variables: VariableArgs,
    loader: Loader,
    scenario: Option<String>,
    /// Set when the mock was copied into a temporary workspace to run.
    loose: Option<Loose>,
}

impl Source {
    pub async fn read(
        root: PathBuf,
        mock: String,
        variables: &VariableArgs,
        loader: &Loader,
        scenario: Option<String>,
        loose: Option<Loose>,
    ) -> Result<Self> {
        Ok(Self {
            root,
            mock,
            variables: variables.clone(),
            loader: loader.clone(),
            scenario,
            loose,
        })
    }

    async fn reload(&mut self) -> Result<(Plan, Redactor, String)> {
        if let Some(loose) = &mut self.loose {
            loose.load()?;
        }
        self.plan().await
    }

    fn watched(&self) -> Vec<(PathBuf, bool)> {
        match &self.loose {
            Some(loose) => loose.watched(),
            None => vec![(self.root.clone(), true)],
        }
    }

    async fn plan(&self) -> Result<(Plan, Redactor, String)> {
        let space = Workspace::open(&self.root).with_context(|| self.root.display().to_string())?;
        let (scopes, redactor) =
            mock::scopes(&space, &self.mock, &self.variables, &self.loader).await?;
        let plan = Plan::read(&space, &self.mock, &scopes)?;
        let manifest = space.manifest().id.clone();
        Ok((plan, redactor, manifest))
    }
}

pub struct Serving {
    pub source: Source,
    /// `None` is the port in the mock's file, or another one when that is taken.
    pub port: Option<PortChoice>,
    pub lan: bool,
    pub output: MockOutput,
    pub verbose: bool,
    pub history: bool,
    pub datasets: Arc<dyn Datasets>,
}

enum Heard {
    Call(Box<CallRecord>),
    Stop,
    Changed,
}

struct Channel(mpsc::UnboundedSender<Heard>);

impl Watcher for Channel {
    fn record(&self, call: CallRecord) {
        let _ = self.0.send(Heard::Call(Box::new(call)));
    }

    fn stop_asked(&self) {
        let _ = self.0.send(Heard::Stop);
    }
}

struct Hidden(Mutex<Redactor>);

impl Hidden {
    fn with<T>(&self, work: impl FnOnce(&Redactor) -> T) -> T {
        work(&self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl Mask for Hidden {
    fn field(&self, name: &str, value: &str) -> String {
        self.with(|redactor| redactor.field(name, value))
    }

    fn url(&self, url: &str) -> String {
        self.with(|redactor| redactor.url(url))
    }

    fn body(&self, text: &str) -> String {
        self.with(|redactor| redactor.body(text))
    }
}

/// Folder written the same way, so two paths can be compared.
pub fn real(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_owned())
}

/// This workspace in the app's data, once the app has opened it on this machine.
pub fn known_space(db: &Db, root: &Path, manifest: &str) -> Option<WorkspaceRow> {
    let spaces = db.workspaces().ok()?;
    spaces
        .into_iter()
        .find(|space| space.manifest == manifest && real(Path::new(&space.path)) == real(root))
}

/// Run history in the app's data, once the app has opened this workspace on this machine.
struct History {
    db: Db,
    run: i64,
}

impl History {
    fn start(root: &Path, manifest: &str, mock: &str, name: &str, port: u16) -> Option<Self> {
        let db = vault::open().ok()??;
        let space = known_space(&db, root, manifest)?;
        let run = db
            .start_mock_run(
                &space.id,
                &NewMockRun {
                    kind: "mock".into(),
                    owner: mock.to_owned(),
                    name: name.to_owned(),
                    source: "cli".into(),
                    port,
                },
            )
            .ok()?;
        Some(Self { db, run })
    }

    fn add(&self, call: &CallRecord, counts: &MockCounts) {
        let row = CallRecord {
            detail: None,
            ..call.clone()
        };
        let row = MockCallRow {
            seq: call.seq,
            at: i64::try_from(call.at).unwrap_or(i64::MAX),
            kind: call.kind.name().into(),
            method: call.method.clone(),
            path: call.path.clone(),
            status: call.status,
            row: serde_json::to_string(&row).unwrap_or_default(),
            detail: call
                .detail
                .as_ref()
                .and_then(|detail| serde_json::to_vec(detail).ok()),
        };
        let counts = serde_json::to_value(counts).unwrap_or_default();
        // A broken history must not stop the mock from replying.
        let _ = self.db.add_mock_calls(self.run, &[row], &counts);
    }

    fn finish(&self) {
        let _ = self.db.finish_mock_run(self.run, "stopped");
    }
}

fn complain(text: &str) {
    let _ = writeln!(io::stderr(), "{text}");
}

pub async fn serve(serving: Serving) -> Result<u8> {
    let Serving {
        mut source,
        port,
        lan,
        output,
        verbose,
        history,
        datasets,
    } = serving;
    let (plan, redactor, manifest) = source.plan().await?;
    let name = plan.name.clone();
    if let Some(scenario) = &source.scenario
        && !plan.has_scenario(scenario)
    {
        bail!("mock \"{name}\" has no scenario \"{scenario}\"");
    }
    let choice = port.unwrap_or(PortChoice::Wanted(plan.port));
    let wanted = plan.port;
    let is_code = plan.declared.is_some();
    let endpoints = match &plan.declared {
        Some(declared) => json!(declared),
        None => json!(plan.endpoints()),
    };
    let warnings = plan.warnings().to_vec();
    let (heard, mut waiting) = mpsc::unbounded_channel();
    let mask = Arc::new(Hidden(Mutex::new(redactor)));
    let token = running::new_token();
    let options = Options {
        run: 0,
        lan,
        token: token.clone(),
        datasets: Some(datasets),
    };
    let watcher = Arc::new(Channel(heard.clone()));
    let live = match Live::start(plan, choice, options, watcher, mask.clone()).await {
        Ok(live) => live,
        Err(error) if error.kind() == io::ErrorKind::AddrInUse => {
            let PortChoice::Exact(port) = choice else {
                return Err(error).context("cannot open a port for the mock");
            };
            let holder = s1post_mock::port::holder(port);
            let holder = holder.map_or_else(String::new, |who| format!(" by {who}"));
            bail!("port {port} is in use{holder}. Pick another port or use --port auto");
        }
        Err(error) => return Err(error).context("cannot open a port for the mock"),
    };
    if let Some(scenario) = &source.scenario {
        live.use_scenario(scenario, None);
    }
    let mut interrupts = Interrupts::listen().context("cannot listen for stop signals")?;
    let port = live.port();
    let url = format!("http://localhost:{port}");
    // Register even on a machine without the app, so `mock list` and `mock stop` see it.
    let data = machine::data_dir().ok();
    let _listed = data.as_ref().and_then(|data| {
        let listed = running::Running {
            mock: source.mock.clone(),
            name: name.clone(),
            workspace: source.root.clone(),
            port,
            token,
            pid: std::process::id(),
            command: true,
            started: running::started_at(std::process::id()),
        };
        running::list_in(data, &listed).ok()
    });
    let history = history
        .then(|| History::start(&source.root, &manifest, &source.mock, &name, port))
        .flatten();
    // The app finds the log line again by this number in the response header.
    if let Some(history) = &history {
        live.record_as(u64::try_from(history.run).unwrap_or_default());
    }
    let changed = heard.clone();
    let on_change = move |result: DebounceEventResult| {
        // Reading a file raises events on some systems, and reloading here reads files.
        if result.is_ok_and(|events| events.iter().any(|event| !event.kind.is_access())) {
            let _ = changed.send(Heard::Changed);
        }
    };
    let mut watcher = new_debouncer(SETTLE, None, on_change).ok();
    if let Some(watcher) = &mut watcher {
        for (path, is_deep) in source.watched() {
            let mode = if is_deep {
                RecursiveMode::Recursive
            } else {
                RecursiveMode::NonRecursive
            };
            let _ = watcher.watch(&path, mode);
        }
    }

    warnings
        .iter()
        .for_each(|warning| complain(&format!("Note: {warning}")));
    if let Some(busy) = live.busy() {
        let holder = busy.holder.as_ref();
        let holder = holder.map_or_else(String::new, |who| format!(" by {who}"));
        complain(&format!(
            "Note: port {wanted} is in use{holder}, so the mock runs on {port}"
        ));
    }
    let lan_url = lan
        .then(s1post_mock::port::lan_address)
        .flatten()
        .map(|address| format!("http://{address}:{port}"));
    match output {
        MockOutput::Ndjson => say(&json!({
            "type": "listening", "name": name, "port": port, "url": url,
            "lanUrl": lan_url, "endpoints": endpoints,
        })
        .to_string()),
        MockOutput::Auto => {
            say(&format!("Mock \"{name}\" is running at {url}"));
            if let Some(lan_url) = &lan_url {
                say(&format!(
                    "Other machines on the network can call {lan_url}. Anyone on the network can call it"
                ));
            }
            let endpoints = endpoints.as_array().map_or(&[][..], Vec::as_slice);
            for one in endpoints.iter().take(SHOWN) {
                let word = |key: &str| one[key].as_str().unwrap_or_default();
                let from = match one["examples"].as_array() {
                    Some(examples) => plural(examples.len(), "example"),
                    None => format!("{}:{}", word("file"), one["line"]),
                };
                say(&format!(
                    "  {:7} {}  ({from})",
                    word("method"),
                    word("path")
                ));
            }
            if endpoints.len() > SHOWN {
                say(&format!(
                    "  and {} more",
                    plural(endpoints.len() - SHOWN, "route")
                ));
            }
            say("Press Ctrl+C to stop.");
        }
    }

    let offset = UtcOffset::current_local_offset().unwrap_or(UtcOffset::UTC);
    let mut counts = MockCounts::default();
    loop {
        let heard = tokio::select! {
            heard = waiting.recv() => heard,
            _ = interrupts.next() => None,
        };
        match heard {
            None | Some(Heard::Stop) => break,
            Some(Heard::Call(call)) => {
                counts.add(&call);
                if let Some(history) = &history {
                    history.add(&call, &counts);
                }
                print(output, verbose, offset, &call);
            }
            Some(Heard::Changed) => match source.reload().await {
                Ok((plan, redactor, _)) => {
                    live.swap(plan);
                    *mask.0.lock().unwrap_or_else(PoisonError::into_inner) = redactor;
                }
                Err(error) => complain(&format!(
                    "Note: still using the previous version: {error:#}"
                )),
            },
        }
    }
    live.stop().await;
    if let Some(history) = &history {
        history.finish();
    }
    match output {
        MockOutput::Ndjson => say(&json!({ "type": "summary", "counts": counts }).to_string()),
        MockOutput::Auto => {
            // Code decides its own 404, sometimes because the record is missing rather than the route.
            let missed = if is_code {
                "returned 404"
            } else {
                "matched no example"
            };
            say(&format!(
                "Stopped. Calls: {}, of which {} {missed}.",
                counts.total, counts.unmatched
            ));
        }
    }
    Ok(0)
}

fn print(output: MockOutput, verbose: bool, offset: UtcOffset, call: &CallRecord) {
    if output == MockOutput::Ndjson {
        let mut line = serde_json::to_value(call).unwrap_or(Value::Null);
        if let Some(object) = line.as_object_mut() {
            let kind = match call.kind {
                CallKind::Call | CallKind::System => "request",
                kind => kind.name(),
            };
            object.insert("type".into(), kind.into());
            if !verbose {
                object.remove("detail");
            }
        }
        say(&line.to_string());
        return;
    }
    let at = OffsetDateTime::from_unix_timestamp_nanos(i128::from(call.at) * 1_000_000);
    let at = at.map_or_else(
        |_| String::new(),
        |at| {
            let at = at.to_offset(offset);
            format!("{:02}:{:02}:{:02} ", at.hour(), at.minute(), at.second())
        },
    );
    if matches!(call.kind, CallKind::Script | CallKind::State) {
        let note = call.note.as_deref().unwrap_or_default();
        let words = [call.method.as_str(), call.path.as_str(), note];
        let words: Vec<&str> = words.into_iter().filter(|word| !word.is_empty()).collect();
        say(&format!("{at}  {}", words.join(" ")));
        return;
    }
    let status = match call.status {
        0 => "no response".to_owned(),
        status => status.to_string(),
    };
    let used = match (&call.example, &call.note) {
        (Some(example), _) => format!("«{}»", example.name),
        (None, Some(note)) => note.clone(),
        (None, None) => String::new(),
    };
    say(&format!(
        "{at}{} {} {status} {used} {} ms",
        call.method, call.path, call.elapsed_ms
    ));
    if !verbose {
        return;
    }
    let Some(detail) = &call.detail else {
        return;
    };
    for (side, message) in [(">", &detail.request), ("<", &detail.response)] {
        for (name, value) in &message.headers {
            say(&format!("  {side} {name}: {value}"));
        }
        if !message.body.is_empty() && !message.base64 {
            say(&format!("  {side} {}", message.body));
        }
    }
}
