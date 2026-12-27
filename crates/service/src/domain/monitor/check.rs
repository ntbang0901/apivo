//! Những thứ sẽ làm một monitor không chạy được hay chạy không như ý, nói trước khi nó chạy.

use std::collections::{BTreeSet, HashSet};

use s1post_core::{Scopes, value_to_text};
use s1post_local::vault_name;
use s1post_model::{Collection, Event, Node};
use s1post_runner::items;
use s1post_store::{Doc, MonitorDoc, Workspace};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{OfMonitor, run, vault};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::{
        run::{Planned, StartRun, data_rows, preview},
        vault::{VaultScripts, builds_names, items_named_in},
    },
    settings::ProxyMode,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) enum CheckKind {
    /// Không còn gì để chạy.
    Gone,
    /// Môi trường đã chọn không còn.
    Environment,
    /// Không đọc được file dữ liệu.
    Data,
    /// Câu hỏi lúc gửi không có giá trị điền sẵn.
    Question,
    /// Két không có mục được dùng.
    VaultMissing,
    /// Két khóa và monitor chưa được giữ bản chép.
    VaultLocked,
    /// Script dùng két mà chưa được luôn cho phép.
    Script,
    /// Phải có người đăng nhập trên trình duyệt.
    Login,
    /// Biến không có giá trị.
    Variable,
    /// Môi trường được đánh dấu là môi trường thật.
    Careful,
    /// Proxy chỉ có trong biến môi trường của terminal.
    Proxy,
}

#[derive(Clone, Debug, Serialize, TS)]
pub(super) struct CheckProblem {
    pub kind: CheckKind,
    pub text: String,
    /// Tên những thứ được nhắc tới trong `text`.
    pub names: Vec<String>,
    /// ID phần tử cần mở ra để sửa.
    pub item: Option<String>,
    /// Lượt chạy theo giờ sẽ không gửi gì.
    pub blocks: bool,
}

fn blocker(kind: CheckKind, text: impl Into<String>) -> CheckProblem {
    CheckProblem {
        kind,
        text: text.into(),
        names: vec![],
        item: None,
        blocks: true,
    }
}

fn note(kind: CheckKind, text: impl Into<String>, names: Vec<String>) -> CheckProblem {
    CheckProblem {
        kind,
        text: text.into(),
        names,
        item: None,
        blocks: false,
    }
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct CheckMonitor {
    /// Monitor đã lưu.
    id: Option<String>,
    /// Hoặc monitor đang soạn, chưa lưu.
    doc: Option<MonitorDoc>,
}

pub(super) async fn check(ctx: Ctx, params: CheckMonitor) -> Result<Vec<CheckProblem>, ApiError> {
    let id = params.id.unwrap_or_default();
    let doc = match params.doc {
        Some(doc) => doc,
        None => {
            let id = id.clone();
            let entry = ctx.files(move |files| files.monitor(&id).cloned()).await?;
            // File hỏng đã nói ở `problem` của monitor; nội dung trống của nó không nói thêm được gì.
            if entry.problem.is_some() {
                return Ok(vec![]);
            }
            (*entry.doc).clone()
        }
    };
    let of = OfMonitor::new(&id, ctx.app.settings(), &doc.send, false);
    let ctx = Ctx {
        monitor: Some(of.into()),
        ..ctx
    };
    problems(&ctx, &id, &doc).await
}

/// `ctx` phải mang cách gửi của monitor.
pub(super) async fn problems(
    ctx: &Ctx,
    monitor: &str,
    doc: &MonitorDoc,
) -> Result<Vec<CheckProblem>, ApiError> {
    let (targets, environment) = (doc.targets.clone(), doc.run.environment.clone());
    let (mut found, has_requests) = ctx
        .files(move |files| Ok(in_files(files, &targets, environment.as_deref())))
        .await?;
    if !has_requests {
        let why = "collection, folder hay request mà monitor chạy không còn nữa";
        found.insert(0, blocker(CheckKind::Gone, why));
    }
    if let Some(problem) = data_problem(ctx, doc).await? {
        found.push(problem);
    }
    if found.iter().any(|one| one.blocks) {
        return Ok(found);
    }
    let config = run::config_of(ctx, doc, None).await?;
    let planned = match preview(ctx, StartRun::of_monitor(doc.targets.clone(), config)).await {
        Ok(planned) => planned,
        Err(error) => {
            found.push(blocker(CheckKind::Gone, error.message));
            return Ok(found);
        }
    };
    let monitor = monitor.to_owned();
    let locked = ctx.app.vault_key_unused().await?.is_none();
    let mut rest = ctx
        .blocking(move |ctx| of_run(ctx, &monitor, &planned, locked))
        .await?;
    found.append(&mut rest);
    Ok(found)
}

/// Kèm `true` khi còn ít nhất một request để chạy.
fn in_files(
    files: &Workspace,
    targets: &[String],
    environment: Option<&str>,
) -> (Vec<CheckProblem>, bool) {
    let mut found = vec![];
    match environment
        .filter(|id| !id.is_empty())
        .map(|id| files.get(id))
    {
        Some(Err(_)) => found.push(blocker(
            CheckKind::Environment,
            "môi trường đã chọn để chạy không còn nữa",
        )),
        Some(Ok(entry)) => {
            if let Doc::Environment(environment) = entry.doc.as_ref()
                && environment.careful
            {
                let name = environment.name.clone();
                let text = format!(
                    "\"{name}\" được đánh dấu là môi trường thật, mà monitor sẽ tự gửi request tới đó"
                );
                found.push(note(CheckKind::Careful, text, vec![name]));
            }
        }
        None => {}
    }
    (found, !run::requests_of(files, targets).is_empty())
}

async fn data_problem(ctx: &Ctx, doc: &MonitorDoc) -> Result<Option<CheckProblem>, ApiError> {
    let path = doc.run.data.trim().to_owned();
    if path.is_empty() {
        return Ok(None);
    }
    let root = ctx.space()?.root.clone();
    let read = tokio::task::spawn_blocking(move || data_rows(&root, &path));
    Ok(read
        .await?
        .err()
        .map(|error| blocker(CheckKind::Data, error.message)))
}

fn locked_out(name: String) -> CheckProblem {
    let text = format!(
        "két đang khóa nên chưa lấy được \"{name}\". Cho monitor giữ một bản, hoặc bỏ mật khẩu két"
    );
    CheckProblem {
        names: vec![name],
        ..blocker(CheckKind::VaultLocked, text)
    }
}

fn of_run(
    ctx: &Ctx,
    monitor: &str,
    planned: &[Planned],
    locked: bool,
) -> Result<Vec<CheckProblem>, ApiError> {
    let space = &ctx.space()?.id;
    let db = ctx.db();
    let mut found = vec![];
    let mut questions = BTreeSet::new();
    let mut vaulted = BTreeSet::new();
    let mut logins = BTreeSet::new();
    let mut unset = BTreeSet::new();
    let mut unallowed = BTreeSet::new();
    let mut scripted = BTreeSet::new();
    let never = ctx.settings().vault.scripts == VaultScripts::Never;
    let mut turned_off = false;
    for part in planned {
        let asked = part.ahead.questions.iter();
        questions.extend(
            asked
                .filter(|question| question.default.is_none())
                .map(|question| question.name.clone()),
        );
        vaulted.extend(part.ahead.vault.iter().map(|name| vault_name(name)));
        logins.extend(part.ahead.logins.iter().cloned());
        let scripts = scripts_of(&part.collection, &part.chosen);
        unset.extend(without_value(part, &scripts));
        for script in &scripts {
            let mut names = BTreeSet::new();
            items_named_in(&Value::String(script.clone()), &mut names);
            let uses_vault = !names.is_empty() || builds_names(script);
            scripted.extend(names.iter().map(|name| vault_name(name)));
            turned_off |= uses_vault && never;
            if uses_vault && !never && !db.allows_vault_script(space, &part.owner, script)? {
                unallowed.extend(names.iter().map(|name| vault_name(name)));
                if names.is_empty() {
                    unallowed.insert(String::new());
                }
            }
        }
    }
    for name in questions {
        let text = format!(
            "request hỏi \"{name}\" lúc gửi và không có giá trị điền sẵn, mà monitor không hỏi được ai"
        );
        found.push(CheckProblem {
            names: vec![name],
            ..blocker(CheckKind::Question, text)
        });
    }
    // Script hỏi một mục không có thì nhận "không có", nên chỉ két khóa mới chặn nó.
    for name in scripted.difference(&vaulted) {
        let item = db
            .vault_item(name)?
            .filter(|item| item.enabled && item.has_value);
        if let Some(item) = item
            && locked
            && vault::copied(ctx, space, monitor, &item)?.is_none()
        {
            found.push(locked_out(name.clone()));
        }
    }
    for name in vaulted {
        let item = db
            .vault_item(&name)?
            .filter(|item| item.enabled && item.has_value);
        let Some(item) = item else {
            let text =
                format!("két không có mục \"{name}\", hoặc mục đó đang tắt hay chưa có giá trị");
            found.push(CheckProblem {
                names: vec![name],
                ..blocker(CheckKind::VaultMissing, text)
            });
            continue;
        };
        if locked && vault::copied(ctx, space, monitor, &item)?.is_none() {
            found.push(locked_out(name));
        }
    }
    if turned_off {
        let text = "có script dùng két, mà script đang bị cấm dùng két trong Cài đặt > Két bí mật";
        found.push(blocker(CheckKind::Script, text));
    }
    if !unallowed.is_empty() {
        let names: Vec<String> = unallowed
            .into_iter()
            .filter(|name| !name.is_empty())
            .collect();
        let text = "có script dùng két mà chưa được luôn cho phép. Chạy tay một lần rồi chọn Luôn cho phép";
        found.push(CheckProblem {
            names,
            ..blocker(CheckKind::Script, text)
        });
    }
    if !logins.is_empty() {
        let names: Vec<String> = logins.into_iter().collect();
        let text = format!(
            "{} cần đăng nhập trên trình duyệt. Token hết hạn mà không tự làm mới được thì monitor bị chặn",
            names.join(", ")
        );
        found.push(note(CheckKind::Login, text, names));
    }
    if !unset.is_empty() {
        let names: Vec<String> = unset.into_iter().collect();
        let text = format!("chưa có giá trị cho: {}", names.join(", "));
        found.push(note(CheckKind::Variable, text, names));
    }
    if let Some(proxy) = terminal_proxy(ctx) {
        found.push(note(CheckKind::Proxy, proxy, vec![]));
    }
    Ok(found)
}

/// Mọi script chạy cùng những request được chọn.
fn scripts_of(collection: &Collection, chosen: &HashSet<String>) -> Vec<String> {
    fn written(events: &[Event], found: &mut Vec<String>) {
        let running = events.iter().filter(|event| !event.disabled);
        let sources = running.map(|event| &event.source);
        found.extend(sources.filter(|source| !source.trim().is_empty()).cloned());
    }
    fn walk(nodes: &[Node], chosen: &HashSet<String>, found: &mut Vec<String>) -> bool {
        let mut any = false;
        for node in nodes {
            match node {
                Node::Folder(folder) => {
                    if walk(&folder.nodes, chosen, found) {
                        written(&folder.events, found);
                        any = true;
                    }
                }
                Node::Item(item) => {
                    if item.id.as_ref().is_some_and(|id| chosen.contains(id)) {
                        written(&item.events, found);
                        any = true;
                    }
                }
            }
        }
        any
    }
    let mut found = vec![];
    walk(&collection.nodes, chosen, &mut found);
    written(&collection.events, &mut found);
    found
}

/// Tên biến mà request dùng nhưng không nơi nào cho giá trị. Script có nhắc tới tên đó thì coi như nó
/// sẽ đặt, vì báo nhầm khiến người dùng thôi đọc cả danh sách.
fn without_value(part: &Planned, scripts: &[String]) -> BTreeSet<String> {
    let value_of = |name: &str| -> Option<String> {
        let Scopes {
            environment,
            collection,
            globals,
            ..
        } = &part.scopes;
        let mut layers = part.data.iter().chain([environment, collection, globals]);
        let found = layers.find_map(|scope| scope.find(name))?;
        let value = value_to_text(&found.value);
        let empty_secret = value.is_empty() && found.kind.as_deref() == Some("secret");
        (!empty_secret).then_some(value)
    };
    let mut missing = vec![];
    for item in items(&part.collection) {
        if item.id.as_ref().is_some_and(|id| part.chosen.contains(id)) {
            item.request.resolve(&value_of, &mut missing);
        }
    }
    let from_elsewhere = |name: &str| {
        name.starts_with(['$', '?'])
            || name.contains([':', '(', ' '])
            || scripts.iter().any(|script| script.contains(name))
    };
    missing
        .into_iter()
        .filter(|name| !from_elsewhere(name))
        .collect()
}

fn terminal_proxy(ctx: &Ctx) -> Option<String> {
    if ctx.settings().proxy.mode != ProxyMode::System {
        return None;
    }
    let name = [
        "HTTPS_PROXY",
        "HTTP_PROXY",
        "ALL_PROXY",
        "https_proxy",
        "http_proxy",
        "all_proxy",
    ]
    .into_iter()
    .find(|name| std::env::var_os(name).is_some_and(|value| !value.is_empty()))?;
    Some(format!(
        "proxy đang lấy từ biến {name} của terminal, lượt chạy nền không thấy nó. Đặt proxy trong Cài đặt"
    ))
}
