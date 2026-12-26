use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
};

use s1post_core::{Scope, Scopes};
use s1post_dynamic::expression::{Question, Resend};
use s1post_model::Collection;
use serde_json::json;

use crate::{
    files::FileAccess,
    fill::carrier,
    options::RunOptions,
    plan::{self, Plan, PlanError},
    responses::pick,
    variables::Variables,
};

/// Những câu phải hỏi trước khi chạy, mỗi tên một lần, theo thứ tự gặp. Tính cả câu hỏi nằm trong
/// biến được dùng và trong những request sẽ được gửi kèm để lấy response.
pub fn questions(
    collection: &Collection,
    options: &RunOptions,
    files: &FileAccess,
) -> Result<Vec<Question>, PlanError> {
    let plan = Plan::new(collection);
    let (mut order, _) = plan::select(&plan, &options.selection)?;
    if !options.picks.is_empty() {
        let picked = options.picks.iter().flat_map(|pick| &pick.items);
        let picked: HashSet<&String> = picked.collect();
        order.retain(|at| picked.contains(&plan.steps[*at].info.id));
    }
    let scopes = Scopes {
        data: options.data.first().cloned().unwrap_or_default(),
        environment: options.environment.clone(),
        globals: options.globals.clone(),
        collection: Scope {
            values: collection.variables.clone(),
            ..Scope::default()
        },
        ..Scopes::default()
    };
    let nothing = HashMap::new();
    let mut found: Vec<Question> = vec![];
    let mut at = 0;
    while at < order.len() {
        let step = &plan.steps[order[at]];
        at += 1;
        let mut def = step.request.clone();
        if def.auth.is_none() {
            def.auth.clone_from(&step.inherited_auth);
        }
        if let Some(call) = step.call.as_ref().filter(|_| options.asks_calls) {
            let mut texts = json!([call.doc, call.raw]);
            def.headers.extend(carrier(&mut texts).headers);
        }
        let variables = Variables {
            scopes: &scopes,
            environment: &nothing,
            files,
            answers: &options.answers,
            responses: &HashMap::new(),
            vault: None,
            defaults: false,
            found: RefCell::default(),
            depth: Cell::default(),
            touched: Cell::default(),
        };
        let filled = variables.fill(&def, |_| true);
        for wanted in filled.wanted {
            let items = plan.steps.iter().map(|step| &*step.info);
            if wanted.resend != Resend::Never
                && let Ok(Some(target)) = pick(&wanted.request, items)
                && !order.contains(&target)
            {
                order.push(target);
            }
        }
        for name in filled.unanswered {
            let question = filled.questions.iter().find(|one| one.name == name);
            let is_new = !found.iter().any(|old| old.name == name);
            found.extend(question.filter(|_| is_new).cloned());
        }
    }
    Ok(found)
}
