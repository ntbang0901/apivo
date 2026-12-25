//! Chạy một script từ đầu tới cuối trên luồng hiện tại.

use std::{
    cell::RefCell,
    mem,
    rc::Rc,
    sync::{Arc, mpsc::Receiver},
    time::{Duration, Instant},
};

use rquickjs::{CatchResultExt, CaughtError, Context, Ctx, Function, Object, Persistent, Runtime};

use crate::{
    EngineConfig, MODULE_REGISTRY, Outcome, Script, ScriptError, assets,
    control::Stop,
    event_loop::EventLoop,
    memory::LimitedAllocator,
    native,
    session::{Message, Session},
    wire::{self, Finished},
};

/// Bộ nhớ cho thêm khi gom kết quả, để script đã dùng hết phần của nó vẫn báo được lỗi.
const FINISH_MEMORY: usize = 64 * 1024 * 1024;

pub(crate) struct Job {
    pub config: EngineConfig,
    pub script: Script,
    pub session: Session,
    pub messages: Receiver<Message>,
    pub idle_limit: Duration,
}

type Tracker = Rc<RefCell<Option<Persistent<Function<'static>>>>>;

pub(crate) fn run(job: Job) -> Outcome {
    let started = Instant::now();
    let Job {
        config,
        mut script,
        session,
        messages,
        idle_limit,
    } = job;
    let session = Rc::new(session);
    let control = Arc::clone(&session.control);
    // Thời hạn dài tới mức đồng hồ không chứa nổi thì coi như không có.
    control.set_deadline(
        script
            .timeout
            .and_then(|timeout| started.checked_add(timeout)),
    );

    let mut finished = Finished::default();
    let mut stop = None;
    let mut stopped_at = String::new();
    session.memory.set_limit(config.memory_limit);
    let error = match start(&config, &session) {
        Err(error) => Some(engine_error(&error.to_string())),
        Ok((context, tracker)) => {
            let hooks = context.with(|ctx| {
                let hooks = prepare(&ctx, &config, &script, &session, &tracker)?;
                let event_loop = EventLoop::new(&ctx, &hooks, &session, &messages, idle_limit);
                stop = event_loop.run(&script);
                stopped_at = event_loop.stopped_at.take();
                Ok(Persistent::save(&ctx, hooks))
            });
            control.allow_finish();
            session
                .memory
                .set_limit(config.memory_limit.saturating_add(FINISH_MEMORY));
            let error = match hooks {
                Err(error) => Some(error),
                Ok(_) if stop == Some(Stop::Cancelled) => None,
                Ok(hooks) => context.with(|ctx| {
                    let reason = stop.map_or(String::new(), |stop| {
                        explain(stop, &script, &session, idle_limit)
                    });
                    match finish(
                        &ctx,
                        hooks,
                        (reason, stop == Some(Stop::Skipped), stopped_at),
                        session.memory.is_exhausted(),
                    ) {
                        Ok(changes) => {
                            finished = changes;
                            None
                        }
                        Err(error) => Some(error),
                    }
                }),
            };
            // Giá trị JavaScript phải được trả lại trước khi runtime mất.
            tracker.borrow_mut().take();
            error
        }
    };

    let mut tests = session.tests.take();
    tests.sort_by_key(|test| test.index);
    mem::take(&mut finished.scopes).apply(&mut script.context.scopes);
    Outcome {
        request: finished.request.take().unwrap_or(script.context.request),
        scopes: script.context.scopes,
        tests,
        next_request: finished.next_request(),
        skip_request: stop == Some(Stop::Skipped),
        visualizer: finished.visualizer(),
        error: finished.error().or(error),
        elapsed: started.elapsed(),
    }
}

fn start(config: &EngineConfig, session: &Session) -> rquickjs::Result<(Context, Tracker)> {
    let runtime = Runtime::new_with_alloc(LimitedAllocator(Rc::clone(&session.memory)))?;
    runtime.set_max_stack_size(config.stack_limit);
    let control = Arc::clone(&session.control);
    runtime.set_interrupt_handler(Some(Box::new(move || control.stop().is_some())));

    let tracker = Tracker::default();
    let target = Rc::clone(&tracker);
    runtime.set_host_promise_rejection_tracker(Some(Box::new(
        move |ctx, promise, reason, is_handled| {
            let hook = target.borrow().clone();
            if let Some(hook) = hook.and_then(|hook| hook.restore(&ctx).ok()) {
                // Hàm này chỉ ghi vào một Map; nó hỏng thì chỉ có thể vì script đang bị dừng.
                let _ = hook
                    .call::<_, ()>((promise, reason, is_handled))
                    .catch(&ctx);
            }
        },
    )));
    Ok((Context::full(&runtime)?, tracker))
}

/// Dựng `pm` và mọi biến toàn cục, trả về các hàm để lái vòng lặp.
fn prepare<'js>(
    ctx: &Ctx<'js>,
    config: &EngineConfig,
    script: &Script,
    session: &Rc<Session>,
    tracker: &Tracker,
) -> Result<Object<'js>, ScriptError> {
    let body = script
        .context
        .response
        .as_ref()
        .map_or(0, |response| session.keep_body(response.body.clone()));
    let make = || -> rquickjs::Result<Object<'js>> {
        let native = native::object(ctx, session)?;
        let boot = assets::load(ctx, "#boot")?.ok_or(rquickjs::Error::Unknown)?;
        let module = Object::new(ctx.clone())?;
        boot.call::<_, ()>((module.clone(),))?;
        let boot: Function = module.get("exports")?;
        let hooks: Object = boot.call((native, wire::input(script, body), MODULE_REGISTRY))?;
        let on_rejection: Function = hooks.get("onRejection")?;
        *tracker.borrow_mut() = Some(Persistent::save(ctx, on_rejection));
        for extension in &config.extensions {
            extension(ctx)?;
        }
        Ok(hooks)
    };
    make().catch(ctx).map_err(|error| caught(&error))
}

fn finish<'js>(
    ctx: &Ctx<'js>,
    hooks: Persistent<Object<'static>>,
    args: (String, bool, String),
    is_memory_full: bool,
) -> Result<Finished, ScriptError> {
    let gather = || -> rquickjs::Result<String> {
        let finish: Function = hooks.restore(ctx)?.get("finish")?;
        finish.call(args)
    };
    let broken = |problem: &str| {
        if is_memory_full {
            return engine_error("script dùng quá giới hạn bộ nhớ");
        }
        engine_error(&format!(
            "không lấy được kết quả của script, thường vì script đã ghi đè hàm có sẵn của JavaScript: {problem}"
        ))
    };
    let json = gather()
        .catch(ctx)
        .map_err(|error| broken(&caught(&error).message))?;
    wire::parse(&json).map_err(|error| broken(&error.to_string()))
}

/// Câu giải thích cho người dùng khi script bị dừng.
fn explain(stop: Stop, script: &Script, session: &Session, idle_limit: Duration) -> String {
    let name = &script.name;
    let repeats = session.timers.borrow().only_endless();
    match stop {
        Stop::Cancelled | Stop::Skipped => String::new(),
        Stop::Idle => format!(
            "script \"{name}\" chỉ còn timer lặp mãi nên bị dừng sau {idle_limit:?}. Kiểm tra setInterval chưa có clearInterval"
        ),
        Stop::Timeout if repeats => {
            timeout_error(script, ". Kiểm tra setInterval chưa có clearInterval").message
        }
        Stop::Timeout => timeout_error(script, "").message,
    }
}

pub(crate) fn timeout_error(script: &Script, hint: &str) -> ScriptError {
    let Script { name, timeout, .. } = script;
    ScriptError {
        name: "TimeoutError".into(),
        message: format!(
            "script \"{name}\" chạy quá {:?} nên bị dừng{hint}",
            timeout.unwrap_or_default()
        ),
        stack: None,
    }
}

pub(crate) fn caught(error: &CaughtError) -> ScriptError {
    match error {
        CaughtError::Exception(exception) => ScriptError {
            name: exception
                .get::<_, String>("name")
                .unwrap_or_else(|_| "Error".into()),
            message: exception.message().unwrap_or_default(),
            stack: exception.stack(),
        },
        other => engine_error(&other.to_string()),
    }
}

pub(crate) fn engine_error(message: &str) -> ScriptError {
    ScriptError {
        name: "InternalError".into(),
        message: message.into(),
        stack: None,
    }
}
