//! Những request app sẽ tự gửi kèm một lần gửi, để hỏi trước khi chúng đổi dữ liệu.

use std::{collections::HashMap, time::SystemTime};

use s1post_runner::{FileAccess, Outside, Resend, SavedRequests, ahead, split_key};
use s1post_store::{AuthDoc, BodyDoc, BodyKind, Doc, RequestDoc, StoreError};
use serde::Serialize;
use ts_rs::TS;

use super::{
    Outgoing, Place, latest::Everywhere, plan::Plan, questions, questions::sending_plan,
    without_scripts,
};
use crate::{ApiError, ctx::Ctx, domain::asks::Replies};

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct SentAlong {
    requests: Vec<Companion>,
    /// A script also picks requests while it runs, which `requests` cannot list.
    chosen_later: bool,
}

#[derive(Serialize, TS)]
pub(super) struct Companion {
    name: String,
    /// Viết hoa. `None` với request gRPC, vì không biết method nào chỉ đọc.
    method: Option<String>,
}

/// Request được gửi kèm vì `$response`, vì phải đăng nhập, hay vì script gọi nó theo tên viết sẵn. Tên
/// mà script tính lúc chạy thì phải chạy mới biết nên chỉ báo là có.
pub(super) async fn sent_along(ctx: Ctx, params: Outgoing) -> Result<SentAlong, ApiError> {
    let plan = match params.doc {
        doc @ Doc::Grpc(_) => Plan::keeping(&ctx, doc, &params.place).await?,
        Doc::WebSocket(socket) if !socket.message.text.is_empty() => {
            message_plan(&ctx, socket.message.text, &params.place).await?
        }
        doc => sending_plan(&ctx, doc, &params.place).await?,
    };
    // Vòng đầu kể mọi request có thể gửi, để biết phải hỏi response của những request nào.
    let (every, _) = found(&ctx, &plan, HashMap::new()).await?;
    let everywhere = Everywhere::new(
        &ctx,
        plan.chosen.clone(),
        HashMap::new(),
        Replies::default(),
    );
    let mut answered = HashMap::new();
    for id in &every {
        if let Ok(Some(answer)) = everywhere.latest(id).await {
            answered.insert(id.clone(), answer.at);
        }
    }
    let (sent, chosen_later) = found(&ctx, &plan, answered).await?;
    let described = ctx.files(move |files| {
        let requests = sent
            .iter()
            .filter_map(|id| {
                let entry = files.get(id).ok()?;
                let method = match entry.doc.as_ref() {
                    Doc::Request(doc) => Some(doc.method.trim().to_uppercase()),
                    Doc::Grpc(_) => None,
                    _ => return None,
                };
                Some(Companion {
                    name: entry.doc.name().to_owned(),
                    method,
                })
            })
            .collect();
        Ok(SentAlong {
            requests,
            chosen_later,
        })
    });
    described.await
}

/// Gửi một tin chỉ thay biến trong chính tin đó: header, xác thực và script đã xong từ lúc nối.
async fn message_plan(ctx: &Ctx, text: String, place: &Place) -> Result<Plan, ApiError> {
    let alone = RequestDoc {
        url: "ws://message".into(),
        auth: Some(AuthDoc {
            kind: "none".into(),
            ..AuthDoc::default()
        }),
        body: BodyDoc {
            kind: BodyKind::Text,
            text,
            ..BodyDoc::default()
        },
        ..RequestDoc::default()
    };
    let mut plan = Plan::of(ctx, Doc::Request(Box::new(alone)), place).await?;
    without_scripts(&mut plan.collection);
    Ok(plan)
}

/// ID những request sẽ gửi kèm, khi `answered` là những request đã có response và nhận lúc nào, cùng
/// việc có script chọn request lúc đang chạy hay không.
async fn found(
    ctx: &Ctx,
    plan: &Plan,
    answered: HashMap<String, SystemTime>,
) -> Result<(Vec<String>, bool), ApiError> {
    let mut options = plan.options(ctx);
    options.asks_calls = true;
    let is_logged_in = questions::logged_in(ctx, &options)?;
    let (collection, target) = (plan.collection.clone(), plan.target.clone());
    ctx.files(move |files| {
        let has_answer = |key: &str, resend: Resend| {
            let id = files.find_request(key, split_key).ok().flatten();
            let at = answered.get(id.as_deref().unwrap_or(key));
            at.is_some_and(|at| match resend {
                Resend::Never | Resend::Missing => true,
                Resend::Older(seconds) => at.elapsed().unwrap_or_default().as_secs() < seconds,
                Resend::Always => false,
            })
        };
        let outside = Outside {
            files: &FileAccess::new(files.root()),
            is_logged_in: &is_logged_in,
            find: &|key| files.request_at_home(key, split_key),
            has_answer: &has_answer,
        };
        let found = ahead(&collection, &options, &outside)
            .map_err(|error| StoreError::Refused(error.to_string()))?;
        let others = found.requests.into_iter().filter(|id| *id != target);
        Ok((others.collect(), found.chooses_later))
    })
    .await
}
