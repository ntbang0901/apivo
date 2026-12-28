//! The requests the app sends along with a send by itself, to ask before they change data.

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
    /// Upper case. `None` for a gRPC request, as nothing says which method only reads.
    method: Option<String>,
}

/// Requests sent along because of `$response`, because of a login, or because a script runs them by a
/// written name. A name the script works out while running cannot be listed, only reported.
pub(super) async fn sent_along(ctx: Ctx, params: Outgoing) -> Result<SentAlong, ApiError> {
    let plan = match params.doc {
        doc @ Doc::Grpc(_) => Plan::keeping(&ctx, doc, &params.place).await?,
        Doc::WebSocket(socket) if !socket.message.text.is_empty() => {
            message_plan(&ctx, socket.message.text, &params.place).await?
        }
        doc => sending_plan(&ctx, doc, &params.place).await?,
    };
    // The first pass lists every request that might be sent, to know whose responses to look up.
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

/// Sending a message only fills variables in it: headers, auth and scripts were done on connect.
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

/// IDs of the requests sent along, when `answered` holds those with a response and when it came, and
/// whether some script picks a request while it runs.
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
