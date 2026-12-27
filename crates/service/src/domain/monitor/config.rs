//! Một lượt chạy gì: cấu hình thật sự dùng và những request nằm trong đó.

use std::collections::HashSet;

use s1post_store::{MonitorDoc, RunConfig, RunCookies, Workspace};

use crate::{ApiError, ctx::Ctx};

/// Không nói gì thì một lượt được chạy chừng này.
const USUAL_LIMIT: u32 = 10 * 60 * 1000;

/// Giới hạn ngắn nhất và dài nhất của một lượt, tính bằng mili giây.
pub const RUN_LIMITS: std::ops::RangeInclusive<u32> = 1000..=60 * 60 * 1000;

/// Cấu hình thật sự dùng để chạy.
pub(super) async fn config_of(
    ctx: &Ctx,
    doc: &MonitorDoc,
    timeout_ms: Option<u32>,
) -> Result<RunConfig, ApiError> {
    let mut config = doc.run.clone();
    // Monitor không được đụng tới cookie của người dùng, và cookie cũ không được làm nó đạt.
    config.cookies = RunCookies::Own;
    let limit = timeout_ms.unwrap_or(config.timeout_ms);
    config.timeout_ms = match limit {
        0 => USUAL_LIMIT,
        // File sửa tay hay từ Git về có thể ghi ngoài khoảng này.
        limit => limit.clamp(*RUN_LIMITS.start(), *RUN_LIMITS.end()),
    };
    if !doc.known.is_empty() {
        let targets = doc.targets.clone();
        let known: HashSet<String> = doc.known.iter().cloned().collect();
        let unknown = ctx
            .files(move |files| {
                let found = requests_of(files, &targets);
                Ok(found
                    .into_iter()
                    .filter(|request| !known.contains(&request.id))
                    .map(|request| request.id)
                    .collect::<Vec<_>>())
            })
            .await?;
        config.skip.extend(unknown);
    }
    Ok(config)
}

/// Phạm vi mà người dùng đã chọn request trong đó: folder và collection là chính nó, còn chọn lẻ
/// từng request thì là cả collection chứa chúng.
pub(super) fn scope_of(files: &Workspace, targets: &[String]) -> Vec<String> {
    let widened = targets.iter().map(|id| {
        let is_request = files
            .get(id)
            .is_ok_and(|entry| matches!(entry.doc.as_ref(), s1post_store::Doc::Request(_)));
        let top = is_request.then(|| files.lineage(id).last().map(|top| top.id.clone()));
        top.flatten().unwrap_or_else(|| id.clone())
    });
    widened.collect()
}

/// Mọi request nằm trong những thứ monitor chạy, theo thứ tự trong cây.
pub(super) struct Found {
    pub id: String,
    pub name: String,
    pub method: String,
    /// Tên collection, rồi tới các folder.
    pub path: Vec<String>,
}

pub(super) fn requests_of(files: &Workspace, targets: &[String]) -> Vec<Found> {
    let mut found = vec![];
    let mut seen = HashSet::new();
    let mut waiting: Vec<&str> = targets.iter().rev().map(String::as_str).collect();
    while let Some(id) = waiting.pop() {
        let Ok(entry) = files.get(id) else { continue };
        if !seen.insert(id) {
            continue;
        }
        if let s1post_store::Doc::Request(request) = entry.doc.as_ref() {
            let mut path: Vec<String> = files
                .lineage(id)
                .into_iter()
                .skip(1)
                .map(|entry| entry.doc.name().to_owned())
                .collect();
            path.reverse();
            found.push(Found {
                id: id.to_owned(),
                name: request.name.clone(),
                method: request.method.clone(),
                path,
            });
        }
        waiting.extend(entry.children.iter().rev().map(String::as_str));
    }
    found
}
