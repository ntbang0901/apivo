use std::sync::{Arc, Mutex};

use s1post_core::Scopes;
use s1post_runner::{Event, ItemOutcome, ItemReport, Listener};
use s1post_store::new_id;

use super::report::{Failure, HopView, SendReport, SendState, script_problem, test_view};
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
    last: Mutex<Option<Arc<ItemReport>>>,
    hops: Mutex<Vec<HopView>>,
}

impl Recorder {
    pub fn new(ctx: Ctx, send: String) -> Self {
        Self {
            ctx,
            send: Some(send),
            last: Mutex::default(),
            hops: Mutex::default(),
        }
    }

    pub fn silent(ctx: Ctx) -> Self {
        Self {
            ctx,
            send: None,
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
            Some(item) => SendReport::of(id, at, &item, hops),
            None => SendReport {
                id,
                at,
                hops,
                state: SendState::Cancelled,
                ..SendReport::default()
            },
        }
    }

    fn write(&self, item: Option<&s1post_runner::ItemInfo>, body: ConsoleBody) {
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
                    values: values.clone(),
                },
            ),
            Event::Warning { item, text } => {
                self.write(item.as_deref(), ConsoleBody::Warning { text: text.clone() })
            }
            Event::Traffic {
                item,
                source,
                result,
            } => {
                let hops: Vec<HopView> = s1post_runner::hops(result)
                    .into_iter()
                    .map(HopView::of)
                    .collect();
                if TrafficSource::from(*source).is_own() {
                    lock(&self.hops).extend(hops.iter().cloned());
                }
                self.write(
                    Some(item),
                    ConsoleBody::Traffic {
                        source: TrafficSource::from(*source),
                        hops,
                        error: result.as_ref().err().map(|error| Failure::of(error)),
                    },
                );
            }
            Event::ItemFinished(report) => {
                for failure in &report.script_errors {
                    let problem = script_problem(failure);
                    self.write(Some(&report.item), ConsoleBody::ScriptError { problem });
                }
                if let ItemOutcome::NotSent(reason) = &report.outcome {
                    let text = format!("Không gửi được: {reason}");
                    self.write(Some(&report.item), ConsoleBody::Warning { text });
                }
                *lock(&self.last) = Some(report.clone());
            }
            Event::Test { item, result, .. } => {
                let test = test_view(result, &item.name);
                if test.is_failed() {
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
