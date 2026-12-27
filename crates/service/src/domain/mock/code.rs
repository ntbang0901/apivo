//! Mock viết bằng code: dựng từ nguồn, đổi từ mock trả lời bằng ví dụ, và giữ khớp với nguồn.

use std::{fs, path::Path};

use base64::{Engine, engine::general_purpose::STANDARD};
use s1post_exchange::postman_mocks;
use s1post_mock::{
    BLANK, Freshness, Made, apply_made, freshness, from_source, from_spec, is_link, source_path,
    stored_path, write_made,
};
use s1post_store::{
    Doc, MockAnswers, MockDoc, MockFrom, MockMode, MockSourceKind, Place, StoreError, Workspace,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::make::{free_name, free_port, refused};
use crate::{ApiError, ctx::Ctx, domain::import::Downloader};

/// Cách người dùng muốn dựng mock code.
#[derive(Clone, Copy, Default)]
pub(super) struct Wanted {
    pub mode: MockMode,
    pub sync: bool,
}

/// Nguồn chữ của một đặc tả: file trên máy, link, hoặc chính nội dung.
enum Spec {
    File(String),
    Link(String),
    Content(Vec<u8>),
}

fn spec(root: &Path, source: &Value) -> Result<Spec, ApiError> {
    let text = |key: &str| source[key].as_str().unwrap_or_default();
    Ok(match text("type") {
        "path" => Spec::File(text("path").to_owned()),
        "file" => Spec::Content(
            STANDARD
                .decode(text("content"))
                .map_err(|_| ApiError::invalid("nội dung file gửi lên bị hỏng"))?,
        ),
        _ => {
            let typed = text("text").trim();
            let line = typed.trim_matches(['"', '\'']);
            if is_link(line) && !line.contains(char::is_whitespace) {
                Spec::Link(line.to_owned())
            } else if !line.contains('\n') && source_path(root, line).is_file() {
                Spec::File(line.to_owned())
            } else {
                Spec::Content(text("text").as_bytes().to_vec())
            }
        }
    })
}

async fn download(ctx: &Ctx, link: &str) -> Result<Vec<u8>, ApiError> {
    let downloader = Downloader::new(ctx)?.map_err(ApiError::refused)?;
    let (bytes, _) = downloader.get(link).await.map_err(ApiError::refused)?;
    Ok(bytes)
}

fn new_doc(files: &Workspace, name: &str, environment: Option<String>) -> MockDoc {
    MockDoc {
        name: free_name(files, name),
        port: free_port(files),
        environment: environment.filter(|id| files.get(id).is_ok()),
        answers: MockAnswers::Code,
        ..MockDoc::default()
    }
}

/// Thêm một mock có code vừa sinh. `from` trống thì không có nguồn để giữ khớp.
fn add(
    files: &mut Workspace,
    made: &Made,
    from: Option<MockFrom>,
    environment: Option<String>,
) -> Result<String, StoreError> {
    let mut doc = new_doc(files, &made.name, environment);
    doc.collection = from
        .as_ref()
        .filter(|from| from.kind == MockSourceKind::Collection)
        .map(|from| from.source.clone());
    doc.from = from;
    apply_made(&mut doc, made);
    files.add(Doc::Mock(Box::new(doc)), &Place::default())
}

fn source(kind: MockSourceKind, source: String, wanted: Wanted) -> MockFrom {
    MockFrom {
        kind,
        source,
        mode: wanted.mode,
        sync: wanted.sync,
        ..MockFrom::default()
    }
}

/// Dựng mock code từ collection, bảng dữ liệu hoặc giỏ hàng mẫu.
pub(super) async fn make_from(
    ctx: &Ctx,
    kind: MockSourceKind,
    text: String,
    wanted: Wanted,
    environment: Option<String>,
) -> Result<String, ApiError> {
    ctx.files(move |files| {
        let text = if kind == MockSourceKind::Rows {
            let root = files.root();
            let paths = text
                .lines()
                .map(|line| stored_path(root, &source_path(root, line)));
            paths.collect::<Vec<_>>().join("\n")
        } else {
            text
        };
        // Giỏ hàng mẫu không có nguồn nào để đổi theo.
        let wanted = Wanted {
            sync: wanted.sync && kind != MockSourceKind::Sample,
            ..wanted
        };
        let from = source(kind, text, wanted);
        let made = from_source(files, &from, None).map_err(refused)?;
        add(files, &made, Some(from), environment)
    })
    .await
}

pub(super) async fn make_from_spec(
    ctx: &Ctx,
    given: Value,
    wanted: Wanted,
    environment: Option<String>,
) -> Result<String, ApiError> {
    let root = ctx.space()?.root.clone();
    let (path, fetched) = match spec(&root, &given)? {
        Spec::File(path) => (path, None),
        Spec::Link(link) => {
            let bytes = download(ctx, &link).await?;
            (link, Some(bytes))
        }
        Spec::Content(bytes) => (String::new(), Some(bytes)),
    };
    ctx.files(move |files| {
        let root = files.root().to_owned();
        let is_file = fetched.is_none();
        let text = if is_file {
            stored_path(&root, &source_path(&root, &path))
        } else {
            path.clone()
        };
        // Chữ dán vào thì không còn chỗ nào để đọc lại.
        let wanted = Wanted {
            sync: wanted.sync && !text.is_empty(),
            ..wanted
        };
        let from = source(MockSourceKind::Spec, text, wanted);
        let made = match &fetched {
            Some(bytes) => from_spec(&root, bytes, None, &from),
            None => from_source(files, &from, None),
        };
        let made = made.map_err(refused)?;
        let from = (!from.source.is_empty()).then_some(from);
        add(files, &made, from, environment)
    })
    .await
}

/// Mock code trống, có sẵn một địa chỉ để sửa.
pub(super) async fn make_blank(ctx: &Ctx, environment: Option<String>) -> Result<String, ApiError> {
    ctx.files(move |files| {
        let mut doc = new_doc(files, "Mock JavaScript", environment);
        write_made(&mut doc, BLANK, None);
        files.add(Doc::Mock(Box::new(doc)), &Place::default())
    })
    .await
}

/// Nhập mọi mock trong thư mục `postman/mocks`. Trả ID các mock cùng những gì không chuyển được.
pub(super) async fn import_postman(
    ctx: &Ctx,
    path: String,
) -> Result<(Vec<String>, Vec<String>), ApiError> {
    ctx.files(move |files| {
        let dir = source_path(files.root(), path.trim());
        let found = postman_mocks(&dir).map_err(|error| refused(error.message))?;
        let (mut added, mut warnings) = (vec![], vec![]);
        for one in found {
            let mut doc = one.doc;
            doc.name = free_name(files, &doc.name);
            let used = files.mocks().iter();
            let is_taken = used.filter_map(|id| files.get(id).ok()).any(
                |entry| matches!(entry.doc.as_ref(), Doc::Mock(other) if other.port == doc.port),
            );
            if is_taken {
                doc.port = free_port(files);
            }
            let name = doc.name.clone();
            warnings.extend(
                one.warnings
                    .into_iter()
                    .map(|warning| format!("«{name}»: {warning}")),
            );
            let id = files.add(Doc::Mock(Box::new(doc)), &Place::default())?;
            let home = files.get(&id)?.path.parent().map(Path::to_owned);
            for (file, bytes) in one.files {
                let Some(target) = home.as_ref().map(|home| home.join(&file)) else {
                    continue;
                };
                let written = target
                    .parent()
                    .map_or(Ok(()), fs::create_dir_all)
                    .and_then(|()| fs::write(&target, bytes));
                if written.is_err() {
                    warnings.push(format!("«{name}»: chưa chép được `{}`", file.display()));
                }
            }
            added.push(id);
        }
        Ok((added, warnings))
    })
    .await
}

fn mock_doc(files: &Workspace, id: &str) -> Result<(MockDoc, String), StoreError> {
    let entry = files.get(id)?;
    match entry.doc.as_ref() {
        Doc::Mock(doc) if entry.problem.is_none() => {
            Ok((doc.as_ref().clone(), entry.revision.clone()))
        }
        Doc::Mock(_) => Err(refused("file của mock đang hỏng nên chưa sửa được")),
        _ => Err(refused("không phải mock")),
    }
}

/// Đổi một mock trả lời bằng ví dụ thành code. Kịch bản và lỗi giả giữ nguyên.
pub(super) async fn to_code(ctx: &Ctx, mock: String) -> Result<Vec<String>, ApiError> {
    ctx.files(move |files| {
        let (mut doc, revision) = mock_doc(files, &mock)?;
        if doc.answers == MockAnswers::Code {
            return Ok(vec![]);
        }
        let Some(collection) = doc.collection.clone() else {
            return Err(refused(
                "mock chưa chọn collection nên chưa có gì để viết thành code",
            ));
        };
        let wanted = Wanted {
            mode: MockMode::Static,
            sync: true,
        };
        let from = source(MockSourceKind::Collection, collection, wanted);
        let made = from_source(files, &from, None).map_err(refused)?;
        doc.answers = MockAnswers::Code;
        doc.from = Some(from);
        apply_made(&mut doc, &made);
        for scenario in &mut doc.scenarios {
            scenario.code.get_or_insert_with(|| made.main.clone());
        }
        let pinned = doc.scenarios.iter().filter(|one| !one.pins.is_empty());
        let warnings = pinned
            .map(|one| {
                format!(
                    "kịch bản «{}» đang ghim ví dụ, code không dùng phần ghim đó",
                    one.name
                )
            })
            .collect();
        files.save(&mock, Doc::Mock(Box::new(doc)), Some(&revision))?;
        Ok(warnings)
    })
    .await
}

/// Code của mock so với nguồn.
#[derive(Debug, PartialEq, Serialize, TS)]
#[serde(tag = "state", rename_all = "camelCase")]
pub(super) enum SyncState {
    /// Không có gì phải làm.
    Current,
    /// Nguồn đổi và code vừa được sinh lại.
    Updated,
    /// Nguồn đổi mà code đã sửa tay, người dùng chọn.
    Edited,
    Failed {
        message: String,
    },
}

#[derive(Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
pub(super) enum SyncChoice {
    /// Giữ nguyên code, và thôi hỏi tới khi nguồn đổi lần nữa.
    Keep,
    /// Ghi hai file như người dùng đã ghép.
    Take { main: String, rest: String },
}

/// Nguồn của mock code.
async fn source_of(ctx: &Ctx, mock: &str) -> Result<Option<MockFrom>, ApiError> {
    let id = mock.to_owned();
    ctx.files(move |files| {
        let (doc, _) = mock_doc(files, &id)?;
        Ok(doc.from.filter(|_| doc.answers == MockAnswers::Code))
    })
    .await
}

/// Nội dung tải về khi nguồn là link.
async fn fetch(ctx: &Ctx, from: &MockFrom) -> Result<Option<Vec<u8>>, ApiError> {
    if from.kind == MockSourceKind::Spec && is_link(&from.source) {
        return download(ctx, &from.source).await.map(Some);
    }
    Ok(None)
}

async fn settle(ctx: &Ctx, mock: &str, choice: Option<SyncChoice>) -> Result<SyncState, ApiError> {
    let Some(from) = source_of(ctx, mock).await? else {
        return Ok(SyncState::Current);
    };
    // Tắt tự cập nhật thì không đọc lại nguồn, kẻo mỗi lần chạy lại tải link.
    if choice.is_none() && !from.sync {
        return Ok(SyncState::Current);
    }
    let fetched = fetch(ctx, &from).await?;
    let id = mock.to_owned();
    ctx.files(move |files| {
        let made = from_source(files, &from, fetched.as_deref()).map_err(refused)?;
        let (mut doc, revision) = mock_doc(files, &id)?;
        let state = match choice {
            Some(SyncChoice::Keep) => {
                if let Some(from) = &mut doc.from {
                    from.hash = made.hash();
                }
                SyncState::Current
            }
            Some(SyncChoice::Take { main, rest }) => {
                write_made(&mut doc, &main, Some(&rest));
                if let Some(from) = &mut doc.from {
                    from.hash = made.hash();
                }
                SyncState::Updated
            }
            None => match freshness(&doc, &made) {
                Freshness::Edited => return Ok(SyncState::Edited),
                Freshness::Untouched => {
                    apply_made(&mut doc, &made);
                    SyncState::Updated
                }
                Freshness::Current if from.hash == made.hash() => return Ok(SyncState::Current),
                // Code đã giống bản mới, chỉ cần ghi lại dấu.
                Freshness::Current => {
                    apply_made(&mut doc, &made);
                    SyncState::Current
                }
            },
        };
        files.save(&id, Doc::Mock(Box::new(doc)), Some(&revision))?;
        Ok(state)
    })
    .await
}

/// Sinh lại code khi nguồn đổi mà chưa ai sửa tay. Lỗi của nguồn trả về để người dùng thấy.
pub(super) async fn sync(ctx: &Ctx, mock: &str, choice: Option<SyncChoice>) -> SyncState {
    settle(ctx, mock, choice)
        .await
        .unwrap_or_else(|error| SyncState::Failed {
            message: error.message,
        })
}

/// Nguồn là collection thì đổi theo ngay khi mock đang chạy; file và link chỉ xem lúc chạy hay mở mock.
pub(super) async fn follows_collection(ctx: &Ctx, mock: &str) -> bool {
    let id = mock.to_owned();
    let found = ctx.files(move |files| {
        let (doc, _) = mock_doc(files, &id)?;
        let follows = doc
            .from
            .is_some_and(|from| from.sync && from.kind == MockSourceKind::Collection);
        Ok(follows && doc.answers == MockAnswers::Code)
    });
    found.await.unwrap_or(false)
}

/// Một file sinh ra khác bản đang có.
#[derive(Serialize, TS)]
pub(super) struct SyncFile {
    /// Đường dẫn tính từ thư mục của mock.
    name: String,
    current: String,
    generated: String,
}

pub(super) async fn preview(ctx: &Ctx, mock: &str) -> Result<Vec<SyncFile>, ApiError> {
    let Some(from) = source_of(ctx, mock).await? else {
        return Ok(vec![]);
    };
    let fetched = fetch(ctx, &from).await?;
    let id = mock.to_owned();
    ctx.files(move |files| {
        let made = from_source(files, &from, fetched.as_deref()).map_err(refused)?;
        let (doc, _) = mock_doc(files, &id)?;
        let scenario = doc.default_scenario();
        let main = scenario
            .and_then(|one| one.code.clone())
            .unwrap_or_default();
        let name = scenario.map_or_else(|| "default".to_owned(), |one| one.name.clone());
        let rest = doc
            .helpers
            .iter()
            .flatten()
            .find(|one| one.name == "rest")
            .map(|one| one.code.clone())
            .unwrap_or_default();
        Ok(vec![
            SyncFile {
                name: format!("{name}.js"),
                current: main,
                generated: made.main,
            },
            SyncFile {
                name: "lib/rest.js".into(),
                current: rest,
                generated: made.rest,
            },
        ])
    })
    .await
}
