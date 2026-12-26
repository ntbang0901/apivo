//! Chạy lại test của một request với response đang có, không gửi lại chính request đó.

use std::sync::Arc;

use s1post_core::Headers;
use s1post_model::UrlDef;
use s1post_runner::Replay;
use s1post_script::ResponseView;
use serde::Deserialize;
use ts_rs::TS;

use super::{
    Compose, keep_variables,
    owner::Owners,
    plan::Plan,
    recorder::Recorder,
    report::{Pair, ScriptPhase, ScriptProblem, SendReport, TestView, VisualizerView},
};
use crate::{ApiError, ctx::Ctx, route::Route};

pub(super) fn routes() -> Vec<Route> {
    vec![Route::new("request.retest", retest)]
}

#[derive(Deserialize, TS)]
struct RetestParams {
    /// Request đang soạn, với script vừa sửa.
    request: Compose,
    /// Kết quả của lần gửi có response cần kiểm tra.
    report: SendReport,
}

/// Trả về kết quả cũ, chỉ thay phần do script sau response tạo ra.
async fn retest(ctx: Ctx, params: RetestParams) -> Result<SendReport, ApiError> {
    let RetestParams {
        request,
        mut report,
    } = params;
    let plan = Plan::new(&ctx, &request).await?;
    let replay = replay(&ctx, &report)?;
    let recorder = Arc::new(Recorder::new(ctx.clone(), Some(report.id.clone()), &plan));
    let runner = ctx.space()?.runner(&ctx.app)?;
    let options = plan.options(&ctx);
    let done = runner
        .test_again(&plan.collection, options, replay, recorder.clone())
        .await?;
    keep_variables(&ctx, &plan.scopes(), &done.scopes)?;

    let owners = Owners::of(&plan.collection, &plan.target);
    let redactor = recorder.redactor();
    // Test chạy trước khi gửi vẫn là của lần gửi đó.
    let before = ScriptPhase::BeforeRequest;
    report.tests.retain(|test| test.phase == before);
    report.script_errors.retain(|one| one.phase == before);
    let tests = done.tests.iter();
    report
        .tests
        .extend(tests.map(|test| TestView::of(test, &owners, &redactor)));
    let problems = done.script_errors.iter();
    report
        .script_errors
        .extend(problems.map(|problem| ScriptProblem::of(problem, &owners, &redactor)));
    for text in done.warnings {
        let text = redactor.text(&text).into_owned();
        if !report.warnings.contains(&text) {
            report.warnings.push(text);
        }
    }
    report.visualizer = done.visualizer.map(|view| {
        recorder.veil(VisualizerView {
            template: view.template,
            data: view.data,
            options: view.options,
        })
    });
    Ok(report)
}

fn replay(ctx: &Ctx, report: &SendReport) -> Result<Replay, ApiError> {
    let response = report
        .response
        .as_ref()
        .ok_or_else(|| ApiError::refused("lần gửi này không có response để kiểm tra lại"))?;
    let body = ctx.response(&report.id)?.body.clone();
    let hop = report.hops.first();
    let url = hop.map_or("", |hop| hop.url.as_str());
    let url = UrlDef::parse(url)
        .to_wire(false)
        .map_err(|error| ApiError::refused(error.to_string()))?;
    Ok(Replay {
        url,
        headers: headers(hop.map(|hop| &hop.headers[..]).unwrap_or_default()),
        response: ResponseView {
            status: response.status,
            // HTTP/2 không gửi phần chữ, và script phải thấy đúng như lúc gửi thật.
            reason: match response.version.starts_with("HTTP/1") {
                true => response.reason.clone(),
                false => String::new(),
            },
            headers: headers(&response.headers),
            body,
            time_ms: report.elapsed.round() as u64,
            size: response.body_bytes,
        },
    })
}

fn headers(pairs: &[Pair]) -> Headers {
    let pairs = pairs.iter();
    pairs
        .map(|pair| (pair.name.as_str(), pair.value.as_str()))
        .collect()
}
