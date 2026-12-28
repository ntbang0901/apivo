//! Những thứ sẽ làm một monitor không chạy được hay chạy không như ý, nói trước khi nó chạy.

use s1post_store::{Doc, MonitorDoc, RunMock, Workspace};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{OfMonitor, config, needs::of_run};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::run::{StartRun, data_rows, preview},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) enum CheckKind {
    /// Không còn hay không có gì để chạy.
    Gone,
    /// Môi trường đã chọn không còn.
    Environment,
    /// Không đọc được file dữ liệu, hay không lấy được dòng nào từ dataset.
    Data,
    /// Mock trả lời thay không còn, hay không còn kịch bản đã chọn.
    Mock,
    /// Câu hỏi lúc gửi không có giá trị điền sẵn.
    Question,
    /// Két không có mục được dùng.
    VaultMissing,
    /// Két khóa và monitor chưa được giữ bản chép.
    VaultLocked,
    /// Mục lấy từ kho ngoài mà lượt chạy không có người thì không lấy được.
    Keystore,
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
    /// ID phần tử cần mở ra để sửa. Thứ không còn nữa thì không có.
    pub item: Option<String>,
    /// Lượt chạy theo giờ sẽ không gửi gì.
    pub blocks: bool,
}

pub(super) fn blocker(kind: CheckKind, text: impl Into<String>) -> CheckProblem {
    CheckProblem {
        kind,
        text: text.into(),
        names: vec![],
        item: None,
        blocks: true,
    }
}

pub(super) fn note(kind: CheckKind, text: impl Into<String>, names: Vec<String>) -> CheckProblem {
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
    let (targets, run) = (doc.targets.clone(), doc.run.clone());
    let (mut found, has_requests, is_here, dataset) = ctx
        .files(move |files| {
            let (mut found, has_requests) = in_files(files, &targets, run.environment.as_deref());
            found.extend(run.mocks.iter().filter_map(|one| mock_problem(files, one)));
            let dataset = run.rows.map(|rows| rows.dataset);
            let dataset = dataset.filter(|id| files.get(id).is_ok());
            let is_here = targets.iter().any(|id| files.get(id).is_ok());
            Ok((found, has_requests, is_here, dataset))
        })
        .await?;
    if !has_requests {
        // WebSocket và gRPC nằm trong collection nhưng không chạy cả bộ được.
        let why = match is_here {
            true => "there is no HTTP request to run in the selection",
            false => "a collection, folder or request this monitor runs no longer exists",
        };
        found.insert(0, blocker(CheckKind::Gone, why));
    }
    if let Some(problem) = data_problem(ctx, doc).await? {
        found.push(problem);
    }
    if found.iter().any(|one| one.blocks) {
        return Ok(found);
    }
    let config = config::config_of(ctx, doc, None).await?;
    let planned = match preview(ctx, StartRun::of_monitor(doc.targets.clone(), config)).await {
        Ok(planned) => planned,
        Err(error) => {
            // Còn request và không vướng gì ở trên, nên có hỏi dataset thì chính nó không trả lời.
            let kind = match doc.run.rows {
                Some(_) => CheckKind::Data,
                None => CheckKind::Gone,
            };
            found.push(CheckProblem {
                item: dataset,
                ..blocker(kind, error.message)
            });
            return Ok(found);
        }
    };
    let monitor = monitor.to_owned();
    let key = ctx.app.vault_key_unused().await?;
    let mut rest = ctx
        .blocking(move |ctx| of_run(ctx, &monitor, &planned, key.as_ref()))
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
            "the environment chosen for the run no longer exists",
        )),
        Some(Ok(entry)) => {
            if let Doc::Environment(environment) = entry.doc.as_ref()
                && environment.careful
            {
                let name = environment.name.clone();
                let text = format!(
                    "\"{name}\" is marked as a real environment, and a monitor would send requests there on its own"
                );
                found.push(note(CheckKind::Careful, text, vec![name]));
            }
        }
        None => {}
    }
    (found, !config::requests_of(files, targets).is_empty())
}

fn mock_problem(files: &Workspace, wanted: &RunMock) -> Option<CheckProblem> {
    let mock = files.get(&wanted.mock).ok();
    let Some((Doc::Mock(doc), entry)) = mock.map(|entry| (entry.doc.as_ref(), entry)) else {
        let why = "the mock answering instead of the real server no longer exists";
        return Some(blocker(CheckKind::Mock, why));
    };
    let scenario = wanted.scenario.trim();
    let text = if let Some(problem) = &entry.problem {
        problem.message.clone()
    } else if wanted.url.trim().is_empty() {
        format!(
            "the base address mock \"{}\" answers for is not set",
            doc.name
        )
    } else if !scenario.is_empty() && doc.scenarios.iter().all(|one| one.name != scenario) {
        format!("mock \"{}\" has no scenario \"{scenario}\"", doc.name)
    } else {
        return None;
    };
    Some(CheckProblem {
        names: vec![doc.name.clone()],
        item: Some(entry.id.clone()),
        ..blocker(CheckKind::Mock, text)
    })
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
