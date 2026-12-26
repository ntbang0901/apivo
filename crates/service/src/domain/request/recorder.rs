use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

use s1post_core::{Scopes, value_to_text};
use s1post_runner::{
    Delivery, Event, ItemInfo, ItemOutcome, ItemReport, Listener, Redactor, Reveal, Source,
    TestReport,
};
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
    domain::console::{ConsoleBody, KEEP, Level, TrafficSource},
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
    /// Đã biết thêm bí mật từ lần cuối soát lại các dòng đã ghi.
    learned: AtomicBool,
    owners: Owners,
    target: String,
    environment: Option<String>,
    last: Mutex<Option<Arc<ItemReport>>>,
    /// Những lượt đi ra mạng của chính request.
    own: Mutex<Vec<Delivery>>,
    /// Các dòng console đã ghi, kèm sự kiện gốc để che lại khi biết thêm bí mật.
    written: Mutex<VecDeque<(u64, Event)>>,
}

impl Recorder {
    pub fn new(ctx: Ctx, send: Option<String>, plan: &Plan) -> Self {
        Self {
            ctx,
            send,
            redactor: Mutex::new(plan.redactor()),
            learned: AtomicBool::default(),
            owners: Owners::of(&plan.collection, &plan.target),
            target: plan.target.clone(),
            environment: plan.chosen.clone(),
            last: Mutex::default(),
            own: Mutex::default(),
            written: Mutex::default(),
        }
    }

    /// Kết quả của chính request, không tính các request do script gửi.
    pub fn answer(&self) -> Option<Arc<ItemReport>> {
        lock(&self.last).clone()
    }

    /// Biết cả những bí mật mà script vừa nhận hoặc vừa tính ra.
    pub fn redactor(&self) -> Redactor {
        lock(&self.redactor).clone()
    }

    pub fn finish(&self, at: i64) -> SendReport {
        let id = new_id();
        let redactor = self.redactor();
        let hops = lock(&self.own)
            .iter()
            .flat_map(|result| hops(result, &redactor))
            .collect();
        match self.answer() {
            Some(item) => SendReport::of(id, at, &item, hops, &self.owners, &redactor),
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

    /// Một sự kiện thành các dòng console, đã che theo những bí mật đang biết.
    fn lines(&self, event: &Event) -> Vec<ConsoleBody> {
        let redactor = &*lock(&self.redactor);
        match event {
            Event::Console { level, values, .. } => vec![ConsoleBody::Log {
                level: Level::from(*level),
                masked: hide(values, redactor),
                values: values.clone(),
            }],
            Event::Warning { text, .. } => vec![ConsoleBody::Warning {
                text: redactor.text(text).into_owned(),
            }],
            Event::Traffic { source, result, .. } => vec![ConsoleBody::Traffic {
                source: TrafficSource::from(*source),
                hops: hops(result, redactor),
                error: result
                    .as_ref()
                    .err()
                    .map(|error| Failure::of(error, redactor)),
            }],
            Event::ItemFinished(report) => {
                let owners = self.owners(&report.item);
                let problem = |failure| ScriptProblem::of(failure, &owners, redactor);
                let failures = report.script_errors.iter();
                let mut lines: Vec<_> = failures
                    .map(|failure| ConsoleBody::ScriptError {
                        problem: problem(failure),
                    })
                    .collect();
                if let ItemOutcome::NotSent(reason) = &report.outcome {
                    let text = format!("Không gửi được: {}", redactor.text(reason));
                    lines.push(ConsoleBody::Warning { text });
                }
                lines
            }
            Event::Test {
                item,
                phase,
                result,
            } => {
                let TestStatus::Failed(error) = &result.status else {
                    return vec![];
                };
                let report = TestReport {
                    phase: *phase,
                    owner: owner::blamed(error).unwrap_or_else(|| item.name.clone()),
                    result: result.clone(),
                };
                let test = TestView::of(&report, &self.owners(item), redactor);
                vec![ConsoleBody::TestFailed { test }]
            }
            Event::RunStarted { .. }
            | Event::IterationStarted { .. }
            | Event::ItemStarted { .. }
            | Event::ItemRetried(_)
            | Event::IterationFinished { .. } => vec![],
        }
    }

    /// `shown` chứa những giá trị sắp học. Che nó vẫn ra như cũ thì các dòng đã ghi cũng vậy.
    fn learn(&self, shown: &str, learn: impl FnOnce(&mut Redactor)) {
        let mut redactor = lock(&self.redactor);
        let before = redactor.text(shown).into_owned();
        learn(&mut redactor);
        if redactor.text(shown) != before {
            self.learned.store(true, Ordering::Relaxed);
        }
    }

    /// Trả về `false` khi có quá nhiều bí mật nên không nhớ hết.
    fn learn_traffic(&self, result: &Delivery) -> bool {
        let mut redactor = lock(&self.redactor);
        let mut all = true;
        for hop in s1post_runner::hops(result) {
            all &= redactor.learn_hop(hop);
        }
        self.learned.store(true, Ordering::Relaxed);
        all
    }

    /// Script có thể đặt bí mật mới sau khi đã in nó ra hay gửi nó đi, nên các dòng cũ phải che lại.
    fn hide_again(&self) {
        if !self.learned.swap(false, Ordering::Relaxed) {
            return;
        }
        let written = lock(&self.written);
        let again = |(id, event): &(u64, Event)| Some((*id, self.lines(event).pop()?));
        let bodies = written.iter().filter_map(again).collect();
        self.ctx.app.console().rewrite(&self.ctx, bodies);
    }
}

impl Listener for Recorder {
    fn reveal(&self, found: Reveal<'_>) {
        match found {
            Reveal::Scopes(scopes) => {
                self.learn(&texts(scopes), |redactor| redactor.learn(scopes));
                self.hide_again();
            }
            Reveal::Variable(variable) => self.learn(&value_to_text(&variable.value), |redactor| {
                redactor.learn_variable(variable);
            }),
            Reveal::Login(auth) => {
                let values = auth.params.values().map(value_to_text);
                let values = values.collect::<Vec<_>>().join("\n");
                self.learn(&values, |redactor| redactor.learn_auth(auth));
            }
        }
    }

    fn on(&self, event: &Event) {
        let mut knows_all = true;
        if let Event::Traffic {
            source: Source::Request | Source::Nested,
            item,
            result: Ok(exchange),
        } = event
            && let Ok(space) = self.ctx.space()
        {
            space
                .latest
                .put(&item.id, self.environment.as_deref(), exchange);
        }
        if let Event::Traffic { source, result, .. } = event {
            knows_all = self.learn_traffic(result);
            if TrafficSource::from(*source).is_own() {
                lock(&self.own).push(result.clone());
            }
        }
        if let Event::ItemFinished(report) = event {
            self.hide_again();
            *lock(&self.last) = Some(report.clone());
        }
        let Some(send) = &self.send else {
            return;
        };
        let item = match event {
            Event::Console { item, .. }
            | Event::Traffic { item, .. }
            | Event::Test { item, .. } => Some(&**item),
            Event::Warning { item, .. } => item.as_deref(),
            Event::ItemFinished(report) => Some(&*report.item),
            _ => None,
        };
        let console = self.ctx.app.console();
        for body in self.lines(event) {
            let id = console.write(&self.ctx, send, item, body);
            // Kết thúc một request thì đã biết hết bí mật của nó, không phải che lại nữa.
            if !matches!(event, Event::ItemFinished(_)) {
                let mut written = lock(&self.written);
                written.extend(id.map(|id| (id, event.clone())));
                if written.len() > KEEP {
                    written.pop_front();
                }
            }
        }
        if !knows_all {
            let text = TOO_MANY_SECRETS.to_owned();
            console.write(&self.ctx, send, item, ConsoleBody::Warning { text });
        }
    }
}

fn hops(result: &Delivery, redactor: &Redactor) -> Vec<HopView> {
    let hops = s1post_runner::hops(result).into_iter();
    hops.map(|hop| HopView::of(hop, redactor)).collect()
}

fn hide(values: &[Value], redactor: &Redactor) -> Option<Vec<Value>> {
    let masked: Vec<Value> = values
        .iter()
        .cloned()
        .map(|value| redactor.value(value))
        .collect();
    (masked != values).then_some(masked)
}

/// Giá trị của mọi biến, mỗi biến một dòng.
fn texts(scopes: &Scopes) -> String {
    let Scopes {
        local,
        data,
        environment,
        collection,
        globals,
    } = scopes;
    let all = [local, data, environment, collection, globals];
    let values = all.into_iter().flat_map(|scope| &scope.values);
    let lines: Vec<String> = values
        .map(|variable| value_to_text(&variable.value))
        .collect();
    lines.join("\n")
}
