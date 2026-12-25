use std::sync::{Arc, Mutex};

use s1post_core::Scopes;
use s1post_runner::{Event, ItemInfo, ItemOutcome, ItemReport, Listener, Redactor, TestReport};
use s1post_script::TestStatus;
use s1post_store::new_id;
use serde_json::Value;

use super::{
    failure::Failure,
    owner::{self, Owners},
    plan::Plan,
    report::{HopView, ScriptProblem, SendReport, SendState, TestView},
};
use crate::{
    ctx::Ctx,
    domain::console::{ConsoleBody, Level, TrafficSource},
    space::lock,
};

/// Nghe một lần gửi: đẩy từng dòng ra console ngay khi có, và giữ lại kết quả cuối.
pub(crate) struct Recorder {
    ctx: Ctx,
    /// Trống khi chỉ xem trước, lúc đó không có gì để ghi ra console.
    send: Option<String>,
    redactor: Redactor,
    owners: Owners,
    target: String,
    last: Mutex<Option<Arc<ItemReport>>>,
    hops: Mutex<Vec<HopView>>,
}

impl Recorder {
    pub fn new(ctx: Ctx, send: Option<String>, plan: &Plan) -> Self {
        Self {
            ctx,
            send,
            redactor: plan.redactor(),
            owners: Owners::of(&plan.collection, &plan.target),
            target: plan.target.clone(),
            last: Mutex::default(),
            hops: Mutex::default(),
        }
    }

    /// Kết quả của chính request, không tính các request do script gửi.
    pub fn answer(&self) -> Option<Arc<ItemReport>> {
        lock(&self.last).clone()
    }

    pub fn scopes(&self) -> Option<Arc<Scopes>> {
        self.answer().map(|item| item.scopes.clone())
    }

    pub fn finish(&self, at: i64) -> SendReport {
        let id = new_id();
        let hops = std::mem::take(&mut *lock(&self.hops));
        match self.answer() {
            Some(item) => SendReport::of(id, at, &item, hops, &self.owners, &self.redactor),
            None => SendReport {
                id,
                at,
                hops,
                state: SendState::Cancelled,
                ..SendReport::default()
            },
        }
    }

    /// Request mà script gọi chạy kèm nằm ở chỗ khác trong collection.
    fn owners(&self, item: &ItemInfo) -> Owners {
        if item.id == self.target {
            self.owners.clone()
        } else {
            Owners::only(&item.name, &item.id)
        }
    }

    fn hide(&self, values: &[Value]) -> Option<Vec<Value>> {
        let masked: Vec<Value> = values
            .iter()
            .map(|value| self.redactor.value(value))
            .collect();
        (masked != values).then_some(masked)
    }

    fn write(&self, item: Option<&ItemInfo>, body: ConsoleBody) {
        if let Some(send) = &self.send {
            self.ctx.app.console().write(&self.ctx, send, item, body);
        }
    }
}

impl Listener for Recorder {
    fn on(&self, event: &Event) {
        match event {
            Event::Console {
                item,
                level,
                values,
            } => self.write(
                Some(item),
                ConsoleBody::Log {
                    level: Level::from(*level),
                    masked: self.hide(values),
                    values: values.clone(),
                },
            ),
            Event::Warning { item, text } => {
                let text = self.redactor.text(text).into_owned();
                self.write(item.as_deref(), ConsoleBody::Warning { text })
            }
            Event::Traffic {
                item,
                source,
                result,
            } => {
                let hops: Vec<HopView> = s1post_runner::hops(result)
                    .into_iter()
                    .map(|hop| HopView::of(hop, &self.redactor))
                    .collect();
                if TrafficSource::from(*source).is_own() {
                    lock(&self.hops).extend(hops.iter().cloned());
                }
                self.write(
                    Some(item),
                    ConsoleBody::Traffic {
                        source: TrafficSource::from(*source),
                        hops,
                        error: result
                            .as_ref()
                            .err()
                            .map(|error| Failure::of(error, &self.redactor)),
                    },
                );
            }
            Event::ItemFinished(report) => {
                for failure in &report.script_errors {
                    let owners = self.owners(&report.item);
                    let problem = ScriptProblem::of(failure, &owners, &self.redactor);
                    self.write(Some(&report.item), ConsoleBody::ScriptError { problem });
                }
                if let ItemOutcome::NotSent(reason) = &report.outcome {
                    let text = format!("Không gửi được: {}", self.redactor.text(reason));
                    self.write(Some(&report.item), ConsoleBody::Warning { text });
                }
                *lock(&self.last) = Some(report.clone());
            }
            Event::Test {
                item,
                phase,
                result,
            } => {
                if let TestStatus::Failed(error) = &result.status {
                    let report = TestReport {
                        phase: *phase,
                        owner: owner::blamed(error).unwrap_or_else(|| item.name.clone()),
                        result: result.clone(),
                    };
                    let test = TestView::of(&report, &self.owners(item), &self.redactor);
                    self.write(Some(item), ConsoleBody::TestFailed { test });
                }
            }
            Event::RunStarted { .. }
            | Event::IterationStarted { .. }
            | Event::ItemStarted { .. }
            | Event::ItemRetried(_)
            | Event::IterationFinished { .. } => {}
        }
    }
}
