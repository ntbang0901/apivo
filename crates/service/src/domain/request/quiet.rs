use std::{collections::HashMap, sync::Arc};

use s1post_core::value_to_text;
use s1post_dynamic::expression::Question;
use s1post_runner::{Errand, Event, ItemInfo, ItemReport, Listener, Reveal, RunOptions};
use s1post_script::Clock;
use s1post_store::{Doc, new_id};

use super::{
    Compose, Place,
    latest::Everywhere,
    plan::Plan,
    questions::{self, Asked},
    recorder::Recorder,
};
use crate::{
    ApiError,
    ctx::Ctx,
    domain::{
        asks::{Answer, AskAbout, Overheard, Replies, ask},
        console::{ConsoleBody, Level},
    },
};

/// Chạy một request đã lưu vì việc khác cần kết quả của nó: script vẫn chạy, biến vẫn được giữ lại, và
/// mọi thứ hiện ở console. Không vào lịch sử và không đổi khung response đang mở.
pub(crate) async fn send_quietly(
    ctx: &Ctx,
    request: &str,
    environment: Option<&str>,
) -> Result<Arc<ItemReport>, ApiError> {
    let environment = environment.map(str::to_owned);
    let everywhere = Everywhere::new(ctx, environment, HashMap::new(), Replies::default());
    everywhere.run(request, Errand::default()).await
}

impl Everywhere {
    pub(super) async fn run(
        &self,
        request: &str,
        errand: Errand,
    ) -> Result<Arc<ItemReport>, ApiError> {
        let ctx = &self.ctx;
        let id = request.to_owned();
        let doc = ctx
            .files(move |files| Ok(files.get(&id).ok().map(|entry| entry.doc.clone())))
            .await?
            .ok_or_else(|| ApiError::not_found("this request is no longer in the workspace"))?;
        let Doc::Request(doc) = doc.as_ref() else {
            return Err(ApiError::invalid("only a request can be sent"));
        };
        let name = doc.name.clone();
        let compose = Compose {
            doc: doc.as_ref().clone(),
            place: Place {
                item: Some(request.to_owned()),
                environment: self.environment.clone(),
                answers: Some(self.answers.clone()),
                ..Place::default()
            },
        };
        let mut plan = Plan::new(ctx, &compose).await?;
        let asked = questions::of(ctx, &plan)?;
        // Câu nào cũng có sẵn giá trị thì gửi luôn, không làm phiền.
        if asked.iter().any(|question| question.default.is_none()) {
            let _hold = errand.clock.as_ref().map(Clock::hold);
            plan.answers.extend(self.answers_for(&name, asked).await?);
        }
        let space = ctx.space()?;
        let send = new_id();
        let about = ItemInfo {
            id: request.to_owned(),
            name,
            parents: vec![],
            index: 0,
        };
        let why = "The app sends this request on its own because something else needs its result.";
        let line = ConsoleBody::Log {
            level: Level::Info,
            values: vec![why.into()],
            masked: None,
        };
        ctx.app.console().write(ctx, &send, Some(&about), line);
        let recorder = Arc::new(Recorder::new(ctx.clone(), Some(send), &plan));
        let overheard = self.replies.overheard.clone();
        overheard.join(recorder.clone());
        let listener = Arc::new(Telling {
            recorder: recorder.clone(),
            overheard,
        });
        let options = RunOptions {
            errand,
            // Request gửi kèm tầng sau vẫn dùng kho cookie và cách giữ biến của lần này.
            saved_requests: Some(Arc::new(self.clone())),
            ..plan.options_among(ctx, &self.replies)
        };
        let runner = match &self.jar {
            Some(jar) => space.runner_with(&ctx.app, jar.clone())?,
            None => space.runner(&ctx.app)?,
        };
        let outcome = runner.run(&plan.collection, options, listener).await?;
        if self.keeps_variables {
            plan.absorb(ctx, &outcome)?;
        }
        if self.jar.is_none() {
            space.save_cookies(&ctx.app)?;
        }
        recorder
            .answer()
            .ok_or_else(|| ApiError::internal("the request finished without a result"))
    }

    /// Hỏi người dùng ngay lúc cần gửi `request`. Câu đã hỏi trong lần gửi hay lần chạy này thì dùng
    /// lại câu trả lời.
    async fn answers_for(
        &self,
        request: &str,
        questions: Vec<Question>,
    ) -> Result<HashMap<String, String>, ApiError> {
        let names: Vec<_> = questions.iter().map(|one| one.name.clone()).collect();
        // Câu lỗi chỉ kể những câu không có sẵn giá trị, vì đó mới là thứ đang thiếu.
        let missing = questions.iter().filter(|one| one.default.is_none());
        let missing: Vec<_> = missing.map(|one| one.name.as_str()).collect();
        let missing = missing.join(", ");
        // Monitor chạy một mình thì đi tiếp tới `ask`, nơi ghi lại vì sao nó bị chặn.
        let alone = self.ctx.monitor.as_ref().is_some_and(|of| of.alone);
        if !alone && !self.ctx.app.is_heard() {
            return Err(ApiError::refused(format!(
                "{request} asks for {missing} when sending, so open it and send it once yourself"
            )));
        }
        // Giữ suốt lúc hỏi, để nhiều vòng cùng cần thì chỉ hiện một câu.
        let mut filled = self.replies.filled.lock().await;
        let new: Vec<Asked> = questions
            .into_iter()
            .filter(|one| !filled.contains_key(&one.name))
            .map(Asked::from)
            .collect();
        if !new.is_empty() {
            let about = AskAbout::Questions {
                request: request.to_owned(),
                questions: new.clone(),
            };
            let mut given = match ask(&self.ctx, &self.replies, about).await {
                Answer::Filled(given) => given,
                _ => HashMap::new(),
            };
            for one in new {
                let answer = given.remove(&one.name);
                filled.insert(one.name, answer);
            }
        }
        let answered = names.iter().map(|name| {
            let answer = filled.get(name).cloned().flatten();
            answer.map(|answer| (name.clone(), answer))
        });
        answered.collect::<Option<_>>().ok_or_else(|| {
            ApiError::refused(format!("unanswered: {missing}, so {request} was not sent"))
        })
    }
}

/// Nghe một request được gửi kèm, và nói lại bí mật của nó cho mọi request đang chờ.
struct Telling {
    recorder: Arc<Recorder>,
    overheard: Overheard,
}

impl Listener for Telling {
    fn on(&self, event: &Event) {
        self.recorder.on(event);
    }

    fn reveal(&self, found: Reveal<'_>) {
        match found {
            Reveal::Secret(secret) => return self.overheard.tell(secret),
            // Câu trả lời của ô che tới đây như một biến bí mật.
            Reveal::Variable(variable) if variable.kind.as_deref() == Some("secret") => {
                self.overheard.tell(&value_to_text(&variable.value));
            }
            _ => {}
        }
        self.recorder.reveal(found);
    }
}
