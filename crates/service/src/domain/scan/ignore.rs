//! File `.s1post-scan` của workspace: những giá trị đã được nói là không phải bí mật.

use std::{
    collections::BTreeSet,
    fs, io,
    path::{Component, Path},
};

use s1post_git::{Git, Limit};
use s1post_scan::{IGNORE_FILE, Ignores};
use s1post_store::{kind_of, parse_file, write_atomically};
use serde::Deserialize;
use ts_rs::TS;

use super::{ScanItem, docs, spots};
use crate::{ApiError, AppEvent, ctx::Ctx};

/// Chưa có file thì là danh sách trống với muối mới.
pub(super) fn read(root: &Path) -> Result<Ignores, ApiError> {
    match fs::read_to_string(root.join(IGNORE_FILE)) {
        Ok(text) => Ignores::parse(&text)
            .map_err(|why| ApiError::refused(format!("{why}. Sửa hoặc xóa file rồi làm lại"))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Ignores::new()),
        Err(error) => Err(ApiError::refused(format!(
            "không đọc được file {IGNORE_FILE}: {error}"
        ))),
    }
}

/// Ghi danh sách. File này để cả nhóm dùng chung, nên repo đang bỏ qua nó (mẫu `.s1post-*` của file
/// tạm) thì thêm ngoại lệ.
pub(super) fn write(ctx: &Ctx, root: &Path, ignores: &Ignores) -> Result<(), ApiError> {
    if ignores.ignored.is_empty() {
        // Không còn gì để nhớ thì trả workspace về như lúc chưa bỏ qua giá trị nào.
        return match fs::remove_file(root.join(IGNORE_FILE)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(ApiError::refused(
                format!("không ghi được file {IGNORE_FILE}: {error}"),
            )),
            _ => Ok(()),
        };
    }
    write_atomically(&root.join(IGNORE_FILE), &ignores.to_text())?;
    let git = Git::new(root).with_config(ctx.app.git_config());
    // `check-ignore` không chạy được khi git bị buộc hiểu đường dẫn theo nghĩa đen, nên hỏi qua
    // danh sách file bị bỏ qua.
    let ignored = [
        "ls-files",
        "--others",
        "--ignored",
        "--exclude-standard",
        "--",
    ];
    let is_hidden = Git::repo_of(root).is_some()
        && git
            .run(&[&ignored[..], &[IGNORE_FILE]].concat(), Limit::default())
            .is_ok_and(|listed| !listed.is_empty());
    if is_hidden {
        let path = root.join(".gitignore");
        let mut text = fs::read_to_string(&path).unwrap_or_default();
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&format!("!{IGNORE_FILE}\n"));
        write_atomically(&path, &text)?;
    }
    Ok(())
}

/// Chỉ ra một chỗ tìm được mà không cần nhắc lại giá trị.
#[derive(Clone, Deserialize, TS)]
pub(super) struct ScanSpotRef {
    pub item: String,
    pub pointer: String,
    pub from: u32,
}

/// Chỗ đó trong bản hiện tại của phần tử. Nội dung đã đổi thì báo lỗi, không đoán.
pub(super) fn at<'a>(
    spots: &'a [(String, spots::Spot)],
    place: &ScanSpotRef,
) -> Result<&'a spots::Spot, ApiError> {
    let found = spots.iter().find(|(item, spot)| {
        item == &place.item && spot.pointer == place.pointer && spot.from == place.from
    });
    found.map(|(_, spot)| spot).ok_or_else(|| {
        ApiError::refused("chỗ này đã đổi nên không còn thấy bí mật ở đó. Hãy xem lại rồi làm tiếp")
    })
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct IgnoreParams {
    items: Vec<ScanItem>,
    places: Vec<ScanSpotRef>,
    reason: Option<String>,
    /// Bỏ chúng ra khỏi danh sách, để hoàn tác.
    undo: Option<bool>,
}

/// Nội dung của một file trong workspace mà không phải phần tử, như `README.md`.
fn text_of(root: &Path, path: &str) -> Option<String> {
    let inside = Path::new(path);
    let is_inside = inside
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    is_inside
        .then(|| fs::read_to_string(root.join(inside)).ok())
        .flatten()
}

/// Ghi các giá trị ở những chỗ này vào danh sách bỏ qua của workspace, hoặc bỏ chúng ra.
pub(super) async fn ignore(ctx: Ctx, params: IgnoreParams) -> Result<(), ApiError> {
    let scanner = ctx.secret_scanner().await?;
    let root = ctx.space()?.root.clone();
    let mut found = vec![];
    for (item, doc) in docs(&ctx, params.items).await? {
        let spots = spots::spots(&scanner, &doc)?;
        found.extend(spots.into_iter().map(|spot| (item.clone(), spot)));
    }
    let files: BTreeSet<&str> = params
        .places
        .iter()
        .filter(|place| place.pointer.is_empty())
        .map(|place| place.item.as_str())
        .collect();
    for path in files {
        let text = text_of(&root, path).unwrap_or_default();
        let mut spots = spots::spots_in_text(&scanner, path, &text);
        // File đọc được thành phần tử thì chỉ chú thích của nó được gọi theo đường dẫn.
        let parsed = kind_of(path).and_then(|kind| parse_file(kind, text.as_bytes()).ok());
        if let Some(parsed) = parsed {
            spots.extend(spots::spots_in_comments(&scanner, &text, &parsed.doc)?);
        }
        found.extend(spots.into_iter().map(|spot| (path.to_owned(), spot)));
    }
    let mut ignores = read(&root)?;
    let is_undo = params.undo == Some(true);
    let reason = params.reason.unwrap_or_default();
    let salt = ctx.scan_salt()?;
    let workspace = ctx.space()?.id.clone();
    let mut keys = vec![];
    for place in &params.places {
        let spot = at(&found, place)?;
        let named = spot.place(&place.item);
        if is_undo {
            ignores.remove(spot.value(), &named);
        } else {
            ignores.add(spot.value(), &named, &reason);
        }
        keys.push(spot.key(&salt, &workspace, &place.item));
    }
    write(&ctx, &root, &ignores)?;
    ctx.db().set_scan_ignored(&workspace, &keys, !is_undo)?;
    ctx.emit(AppEvent::ScanChanged);
    Ok(())
}
