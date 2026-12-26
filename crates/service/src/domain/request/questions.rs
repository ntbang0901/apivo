//! Câu phải hỏi trước khi gửi, từ những biến dạng `{{?Mã OTP}}`.

use std::{
    collections::{HashMap, HashSet},
    time::{SystemTime, UNIX_EPOCH},
};

use s1post_core::Auth;
use s1post_dynamic::expression::Question;
use s1post_model::{Collection, Node};
use s1post_runner::{
    FileAccess, LOGIN_REQUEST, RunOptions, Selection, TokenInfo, TokenStore, items, places,
};
use serde::Serialize;
use ts_rs::TS;

use super::{Compose, plan::Plan};
use crate::{ApiError, ctx::Ctx, domain::token::SpaceTokens};

#[derive(Clone, Debug, Serialize, TS)]
pub struct Asked {
    pub name: String,
    /// Giá trị điền sẵn.
    default: Option<String>,
    /// Chỉ chọn một trong số này. Trống là gõ gì cũng được.
    options: Vec<String>,
    /// Không hiện chữ đang gõ và không nhớ cho lần sau.
    masked: bool,
}

impl From<Question> for Asked {
    fn from(question: Question) -> Self {
        Self {
            name: question.name,
            default: question.default,
            options: question.options,
            masked: question.masked,
        }
    }
}

pub(super) async fn questions(ctx: Ctx, params: Compose) -> Result<Vec<Asked>, ApiError> {
    let plan = Plan::new(&ctx, &params).await?;
    Ok(of(&ctx, &plan)?.into_iter().map(Asked::from).collect())
}

pub(super) fn of(ctx: &Ctx, plan: &Plan) -> Result<Vec<Question>, ApiError> {
    wanted(ctx, &plan.collection, plan.options(ctx))
}

/// Câu hỏi của những request sẽ chạy trong `collection`. Request đăng nhập cùng collection thì engine tự
/// gửi nó giữa chừng và không dừng lại hỏi được, nên chưa có token dùng được thì câu của nó cũng phải
/// hỏi trước. Request ở collection khác thì hỏi lúc gửi.
pub(crate) fn wanted(
    ctx: &Ctx,
    collection: &Collection,
    mut options: RunOptions,
) -> Result<Vec<Question>, ApiError> {
    let files = FileAccess::new(&ctx.space()?.root);
    let mut found = s1post_runner::questions(collection, &options, &files)?;
    let logins = logins_needed(ctx, collection, &options)?;
    if !logins.is_empty() {
        options.selection = Selection::Only(logins);
        options.picks.clear();
        for question in s1post_runner::questions(collection, &options, &files)? {
            if !found.iter().any(|old| old.name == question.name) {
                found.push(question);
            }
        }
    }
    Ok(found)
}

/// ID những request đăng nhập trong `collection` mà lần này sẽ phải gửi, qua mọi tầng.
fn logins_needed(
    ctx: &Ctx,
    collection: &Collection,
    options: &RunOptions,
) -> Result<Vec<String>, ApiError> {
    let mut auths = HashMap::new();
    effective_auths(&collection.nodes, collection.auth.as_ref(), &mut auths);
    let all = items(collection);
    let chosen = places(collection, &options.selection)?;
    let mut waiting: Vec<&str> = chosen
        .iter()
        .filter_map(|&at| all[at].id.as_deref())
        .collect();
    let mut seen: HashSet<&str> = waiting.iter().copied().collect();
    let store = SpaceTokens::new(&ctx.app, &ctx.space()?.id);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let now = i64::try_from(now.as_millis()).unwrap_or(i64::MAX);
    let mut logins = vec![];
    while let Some(id) = waiting.pop() {
        let Some(Some(auth)) = auths.get(id) else {
            continue;
        };
        if auth.kind != LOGIN_REQUEST {
            continue;
        }
        let Ok(info) = TokenInfo::of_login(auth, "", &options.environment) else {
            continue;
        };
        // Đọc không được thì coi như chưa có: hỏi thừa một câu còn hơn hỏng giữa chừng.
        if store
            .load(&info.key)
            .is_ok_and(|token| token.is_some_and(|one| one.is_fresh(false, now)))
        {
            continue;
        }
        let Some(login) = auth.text("request") else {
            continue;
        };
        let Some((&login, _)) = auths.get_key_value(login.trim()) else {
            continue;
        };
        logins.push(login.to_owned());
        if seen.insert(login) {
            waiting.push(login);
        }
    }
    Ok(logins)
}

/// Phần xác thực mà mỗi request thật sự dùng, theo ID.
pub(crate) fn effective_auths<'a>(
    nodes: &'a [Node],
    inherited: Option<&'a Auth>,
    found: &mut HashMap<&'a str, Option<&'a Auth>>,
) {
    for node in nodes {
        match node {
            Node::Folder(folder) => {
                let auth = folder.auth.as_ref().or(inherited);
                effective_auths(&folder.nodes, auth, found);
            }
            Node::Item(item) => {
                if let Some(id) = &item.id {
                    found.insert(id, item.request.auth.as_ref().or(inherited));
                }
            }
        }
    }
}
