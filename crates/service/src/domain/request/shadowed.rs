use s1post_runner::ItemOutcome;
use s1post_store::Doc;

use super::{
    Place,
    plan::Plan,
    rehearse,
    report::{Pair, PreviewHeader},
    without_scripts,
};
use crate::ctx::Ctx;

/// Những header app có thể tự thêm mà một dòng người dùng gõ trùng tên sẽ đứng thay.
const AUTOMATIC: [&str; 8] = [
    "accept",
    "accept-encoding",
    "cache-control",
    "connection",
    "content-length",
    "content-type",
    "host",
    "user-agent",
];

/// Header app đã tự thêm nếu người dùng không gõ dòng cùng tên, để giao diện nói được dòng nào đang
/// đè dòng nào. Phải dựng thử lần hai, nên chỉ làm khi có dòng trùng tên.
pub(super) async fn shadowed(ctx: &Ctx, doc: &Doc, place: &Place) -> Vec<PreviewHeader> {
    let is_typed = |name: &str| {
        let common = doc.common();
        let mut rows = common.iter().flat_map(|common| common.headers);
        rows.any(|row| row.enabled && row.name.trim().eq_ignore_ascii_case(name))
    };
    let typed: Vec<&str> = AUTOMATIC
        .into_iter()
        .filter(|name| is_typed(name))
        .collect();
    if typed.is_empty() {
        return vec![];
    }
    without_typed(ctx, doc.clone(), place, &typed)
        .await
        .unwrap_or_default()
}

async fn without_typed(
    ctx: &Ctx,
    mut doc: Doc,
    place: &Place,
    typed: &[&str],
) -> Option<Vec<PreviewHeader>> {
    let is_one_of = |name: &str| {
        typed
            .iter()
            .any(|one| name.trim().eq_ignore_ascii_case(one))
    };
    doc.common_mut()?
        .headers
        .retain(|row| !is_one_of(&row.name));
    let mut plan = Plan::of(ctx, doc, place).await.ok()?;
    without_scripts(&mut plan.collection);
    let recorder = rehearse(ctx, &plan, None).await.ok()?;
    let ItemOutcome::Preview { request, .. } = &recorder.rehearsed().ok()?.outcome else {
        return None;
    };
    let redactor = recorder.redactor();
    let sent = Pair::sent(&request.headers, &redactor);
    Some(
        sent.into_iter()
            .filter(|pair| is_one_of(&pair.name))
            .map(|pair| PreviewHeader::new(pair, true))
            .collect(),
    )
}
