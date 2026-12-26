use std::sync::{Arc, Mutex};

use s1post_runner::{Delivery, Event, ItemOutcome, ItemReport, Listener, Redactor, Reveal};
use s1post_store::new_id;

use super::report::{Failure, HopView, SendReport, SendState, script_problem, test_view};
use crate::{
    ctx::Ctx,
    domain::console::{ConsoleBody, Level, TrafficSource},
    space::lock,
};

const TOO_MANY_SECRETS: &str = "Có body chứa quá nhiều token nên app chỉ nhớ 10.000 cái đầu. \
     Script in lại những cái sau thì không che được.";

/// Nghe một lần gửi: đẩy từng dòng ra console ngay khi có, và giữ lại kết quả cuối.
pub(crate) struct Recorder {
    ctx: Ctx,
    /// Trống khi chỉ xem trước, lúc đó không có gì để ghi ra console.
    send: Option<String>,
    /// Học thêm trong lúc chạy, vì script và server có thể đưa ra bí mật mới, ví dụ token vừa đăng
    /// nhập được.
    redactor: Mutex<Redactor>,
    last: Mutex<Option<Arc<ItemReport>>>,
    hops: Mutex<Vec<HopView>>,
}

impl Recorder {
    pub fn new(ctx: Ctx, send: Option<String>, redactor: Redactor) -> Self {
        Self {
            ctx,
            send,
            redactor: Mutex::new(redactor),
            last: Mutex::default(),
            hops: Mutex::default(),
        }
    }

    /// Kết quả của chính request, không tính các request do script gửi.
    pub fn answer(&self) -> Option<Arc<ItemReport>> {
        lock(&self.last).clone()
    }

    /// Biết mọi bí mật đã gặp tính tới lúc này.
    pub fn redactor(&self) -> Redactor {
        lock(&self.redactor).clone()
    }

    pub fn finish(&self, at: i64) -> SendReport {
        let id = new_id();
        let hops = std::mem::take(&mut *lock(&self.hops));
        match self.answer() {
            Some(item) => SendReport::of(id, at, &item, hops, &lock(&self.redactor)),
            None => SendReport {
                id,
                at,
                hops,
                state: SendState::Cancelled,
                ..SendReport::default()
            },
        }
    }

    /// Kèm theo việc có nhớ hết các bí mật vừa gặp không.
    fn views(&self, result: &Delivery) -> (Vec<HopView>, bool) {
        let hops = s1post_runner::hops(result);
        let mut redactor = lock(&self.redactor);
        let mut knows_all = true;
        for hop in &hops {
            knows_all &= redactor.learn_hop(hop);
        }
        let views = hops.iter().map(|hop| HopView::of(hop, &redactor));
        (views.collect(), knows_all)
    }

    fn write(&self, item: Option<&s1post_runner::ItemInfo>, body: ConsoleBody) {
        if let Some(send) = &self.send {
            self.ctx.app.console().write(&self.ctx, send, item, body);
        }
    }
}

impl Listener for Recorder {
    fn reveal(&self, found: Reveal<'_>) {
        let mut redactor = lock(&self.redactor);
        match found {
            Reveal::Scopes(scopes) => redactor.learn(scopes),
            Reveal::Variable(variable) => redactor.learn_variable(variable),
            Reveal::Login(auth) => redactor.learn_auth(auth),
        }
    }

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
                let (hops, knows_all) = self.views(result);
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
                if !knows_all {
                    let text = TOO_MANY_SECRETS.to_owned();
                    self.write(Some(item), ConsoleBody::Warning { text });
                }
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
