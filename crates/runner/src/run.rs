use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use s1post_core::{Scope, Scopes};
use s1post_http::{Client, ClientConfig, HttpError};
use s1post_model::Collection;
use s1post_script::{Engine, EngineConfig, NextRequest, ScriptError};
use tokio::{task::yield_now, time::sleep};

use crate::{
    event::{Event, ItemReport, Listener, Reveal},
    item::{Finished, Turn},
    logins::Logins,
    options::{Retry, RunOptions, RunnerConfig},
    plan::{self, ItemInfo, Plan, PlanError},
    reminders::Reminders,
    saved::Errand,
    session::{Session, Tools},
    tokens::Desk,
};

/// Chạy collection. Dựng một lần rồi dùng lại, để giữ kết nối và cookie giữa các lần chạy.
#[derive(Clone)]
pub struct Runner {
    tools: Arc<Tools>,
}

#[derive(Debug, thiserror::Error)]
pub enum RunnerError {
    #[error(transparent)]
    Http(#[from] HttpError),
    #[error("không khởi động được phần chạy script: {0}")]
    Script(#[from] ScriptError),
}

#[derive(Clone, Debug)]
pub struct RunOutcome {
    pub end: RunEnd,
    /// Biến khi kết thúc, để người gọi quyết định có lưu lại không. Hết giờ thì đây là biến trước request đang
    /// dở; bản mới hơn nằm ở [`Reveal::Scopes`] cuối cùng.
    pub scopes: Scopes,
    pub elapsed: Duration,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunEnd {
    Completed,
    /// Dừng ở chỗ hỏng đầu tiên vì được yêu cầu như vậy.
    StoppedOnFailure,
    TimedOut,
}

impl Runner {
    pub fn new(mut config: RunnerConfig) -> Result<Self, RunnerError> {
        let client = Client::new(ClientConfig {
            cookies: Some(config.jar.clone()),
            ..std::mem::take(&mut config.client)
        })?;
        let usual = EngineConfig::default();
        let engine = Engine::new(EngineConfig {
            memory_limit: config.script_memory.unwrap_or(usual.memory_limit),
            dynamic: Arc::new(s1post_dynamic::generate),
            extensions: vec![|ctx| s1post_webapi::install(ctx)],
            ..usual
        })?;
        Ok(Self {
            tools: Arc::new(Tools::new(config, client, engine)),
        })
    }

    /// Nơi lấy token theo đúng cài đặt gửi của request `id` trong `collection`. `None` khi không có request đó.
    pub fn desk(
        &self,
        collection: &Collection,
        id: &str,
        options: &RunOptions,
        listener: Arc<dyn Listener>,
    ) -> Option<Desk> {
        let steps = Plan::new(collection).steps;
        let step = steps.into_iter().find(|step| step.info.id == id)?;
        let settings =
            self.tools
                .request_settings(&step.settings, &options.settings, options.limits);
        Some(Desk::new(
            &self.tools,
            settings.send,
            listener,
            step.info,
            Arc::default(),
            vec![],
        ))
    }

    /// Chạy tới hết, tới chỗ hỏng đầu tiên hoặc tới khi hết giờ. Bỏ future này thì dừng ngay.
    pub async fn run(
        &self,
        collection: &Collection,
        options: RunOptions,
        listener: Arc<dyn Listener>,
    ) -> Result<RunOutcome, PlanError> {
        let plan = Plan::new(collection);
        let (order, notes) = plan::select(&plan, &options.selection)?;
        let rows = u32::try_from(options.data.len()).unwrap_or(u32::MAX);
        let iterations = options.iterations.unwrap_or(rows.max(1));
        let session = Arc::new(Session {
            tools: self.tools.clone(),
            scripts: self.tools.engine.environment(),
            steps: plan.steps,
            limits: options.limits,
            settings: options.settings,
            require_variables: options.require_variables,
            stop_on_failure: options.stop_on_failure,
            stop_on_error: options.stop_on_error,
            preview: options.preview,
            vault: options.vault,
            released: Arc::default(),
            listener,
            reminders: Reminders::default(),
            logins: Logins::default(),
            warnings: Mutex::default(),
            saved_requests: options.saved_requests,
            questions: options.answers,
            answers: Mutex::default(),
        });
        session.emit(Event::RunStarted {
            collection: collection.name.clone(),
            iterations,
            requests: order.len(),
        });
        for text in notes {
            session.emit(Event::Warning { item: None, text });
        }
        let mut run = Run {
            session: &session,
            order,
            iterations,
            data: options.data,
            delay: options.delay,
            retry: options.retry,
            started: false,
            errand: options.errand,
            scopes: Scopes {
                environment: options.environment,
                globals: options.globals,
                collection: Scope {
                    values: collection.variables.clone(),
                    ..Scope::default()
                },
                ..Scopes::default()
            },
        };
        let clock = Instant::now();
        let end = match options.limits.total {
            Some(limit) => tokio::time::timeout(limit, run.drive())
                .await
                .unwrap_or(RunEnd::TimedOut),
            None => run.drive().await,
        };
        Ok(RunOutcome {
            end,
            scopes: run.scopes,
            elapsed: clock.elapsed(),
        })
    }
}

struct Run<'a> {
    session: &'a Arc<Session>,
    /// Vị trí các request sẽ chạy trong mỗi vòng.
    order: Vec<usize>,
    iterations: u32,
    data: Vec<Scope>,
    delay: Duration,
    retry: Option<Retry>,
    started: bool,
    errand: Errand,
    scopes: Scopes,
}

/// Đi đâu sau một request.
enum Next {
    To(usize),
    EndIteration,
    EndRun,
}

impl Run<'_> {
    async fn drive(&mut self) -> RunEnd {
        for iteration in 0..self.iterations {
            self.session.emit(Event::IterationStarted { iteration });
            let row = self.data.get(iteration as usize).or(self.data.last());
            self.scopes.data = row.cloned().unwrap_or_default();
            self.session.listener.reveal(Reveal::Scopes(&self.scopes));
            let mut at = 0;
            let mut stopped = false;
            while at < self.order.len() {
                match self.step(at, iteration).await {
                    Next::To(next) => at = next,
                    Next::EndIteration => break,
                    Next::EndRun => {
                        stopped = true;
                        break;
                    }
                }
            }
            self.session.emit(Event::IterationFinished { iteration });
            if stopped {
                return RunEnd::StoppedOnFailure;
            }
        }
        RunEnd::Completed
    }

    async fn step(&mut self, at: usize, iteration: u32) -> Next {
        if std::mem::replace(&mut self.started, true) {
            pause(self.delay).await;
        }
        let Finished {
            mut report, next, ..
        } = self.attempt_until_good(at, iteration).await;
        let failed_test = report.failed_tests().next().is_some();
        let step = if self.session.stops_at(report.has_error(), failed_test) {
            Next::EndRun
        } else {
            self.follow(next, at, &report.item)
        };
        report.warnings = self.session.take_warnings();
        self.session.emit(Event::ItemFinished(Arc::new(report)));
        step
    }

    fn follow(&self, next: Option<NextRequest>, at: usize, item: &Arc<ItemInfo>) -> Next {
        let name = match next {
            None => return Next::To(at + 1),
            Some(NextRequest::Stop) => return Next::EndIteration,
            Some(NextRequest::Go(name)) if name.is_empty() => return Next::EndIteration,
            Some(NextRequest::Go(name)) => name,
        };
        let steps = &self.session.steps;
        let Some(next) = plan::find_next(steps, &self.order, &name) else {
            self.session.warn(item, format!(
                "setNextRequest chỉ tới \"{name}\" nhưng lần chạy này không có request đó, nên vòng lặp dừng ở đây"
            ));
            return Next::EndIteration;
        };
        let count = plan::count_named(steps, &self.order, &name);
        if count > 1 {
            let text = format!(
                "có {count} request tên \"{name}\", setNextRequest chọn cái cuối cùng. Dùng ID để chọn request khác"
            );
            if self.session.reminders.is_new(&text) {
                self.session.warn(item, text);
            }
        }
        Next::To(next)
    }

    async fn attempt_until_good(&mut self, position: usize, iteration: u32) -> Finished {
        let mut attempt = 1;
        let step = &self.session.steps[self.order[position]];
        loop {
            let turn = Turn {
                position,
                iteration,
                iteration_count: self.iterations,
                attempt,
                depth: 0,
                errand: self.errand.clone().with(&step.info.id),
            };
            self.session.emit(Event::ItemStarted {
                item: step.info.clone(),
                iteration,
                attempt,
            });
            let finished = self.session.perform(step, turn, self.scopes.clone()).await;
            self.scopes.clone_from(&finished.scopes);
            match self.retry {
                Some(retry) if attempt <= retry.times && needs_retry(&finished.report, retry) => {
                    let report = Arc::new(finished.report);
                    self.session.emit(Event::ItemRetried(report));
                    pause(retry.wait).await;
                    attempt += 1;
                }
                _ => return finished,
            }
        }
    }
}

/// `sleep(0)` vẫn chờ tới nhịp đồng hồ kế tiếp, khoảng 1 ms cho mỗi request. Vẫn nhường một lần để
/// lần chạy không gửi gì cũng dừng được giữa chừng.
async fn pause(time: Duration) {
    if time.is_zero() {
        yield_now().await;
    } else {
        sleep(time).await;
    }
}

fn needs_retry(report: &ItemReport, retry: Retry) -> bool {
    let bad_status = report
        .exchange()
        .is_some_and(|exchange| exchange.response().status >= 400);
    report.failed() || (retry.on_error_status && bad_status)
}
