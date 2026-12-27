//! Giữ code của mock khớp với nguồn mà nó được sinh ra.

use s1post_mock::{Freshness, apply_made, freshness, from_source, write_made};
use s1post_store::{Doc, MockAnswers, MockFrom, MockSourceKind};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{code::mock_doc, make::refused, source};
use crate::{ApiError, ctx::Ctx};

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

async fn settle(ctx: &Ctx, mock: &str, choice: Option<SyncChoice>) -> Result<SyncState, ApiError> {
    let Some(from) = source_of(ctx, mock).await? else {
        return Ok(SyncState::Current);
    };
    // Tắt tự cập nhật thì không đọc lại nguồn, kẻo mỗi lần chạy lại tải link.
    if choice.is_none() && !from.sync {
        return Ok(SyncState::Current);
    }
    let fetched = source::fetch(ctx, &from).await?;
    let may_read = source::may_read(ctx)?;
    let id = mock.to_owned();
    // Ghi file ngay dưới chân người đang gõ thì lần lưu của họ thành xung đột.
    let is_typing = ctx.db().drafts(&ctx.space()?.id)?.contains_key(mock);
    ctx.files(move |files| {
        let made = from_source(files, &from, &fetched, &may_read).map_err(refused)?;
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
                Freshness::Untouched if is_typing => return Ok(SyncState::Edited),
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

/// Nguồn là collection hay dataset thì đổi theo ngay khi mock đang chạy; file và link chỉ xem lúc chạy
/// hay mở mock.
pub(super) async fn follows_workspace(ctx: &Ctx, mock: &str) -> bool {
    let id = mock.to_owned();
    let found = ctx.files(move |files| {
        let (doc, _) = mock_doc(files, &id)?;
        let follows = doc.from.is_some_and(|from| {
            let here = [MockSourceKind::Collection, MockSourceKind::Dataset];
            from.sync && here.contains(&from.kind)
        });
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
    let fetched = source::fetch(ctx, &from).await?;
    let may_read = source::may_read(ctx)?;
    let id = mock.to_owned();
    ctx.files(move |files| {
        let made = from_source(files, &from, &fetched, &may_read).map_err(refused)?;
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
