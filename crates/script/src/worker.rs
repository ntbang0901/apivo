//! Luồng giữ môi trường JavaScript và chạy lần lượt các script được giao.

use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    io,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use bytes::Bytes;
use rquickjs::{CatchResultExt, Context, Ctx, Function, Object, Persistent, Runtime};
use tokio::{runtime::Handle, sync::oneshot};

use crate::{
    EngineConfig, Host, HostError, MODULE_REGISTRY, Outcome, Script, ScriptError, assets,
    bodies::Bodies,
    control::{Control, Stop},
    engine::STACK_MARGIN,
    memory::{Budget, LimitedAllocator},
    native,
    run::{self, Stage, caught, engine_error},
    session::Reply,
};

/// Môi trường đã hỏng từ trước khi script này chạy.
pub(crate) struct Unusable;

pub(crate) struct Job {
    pub script: Arc<Script>,
    pub host: Arc<dyn Host>,
    pub control: Arc<Control>,
    pub runtime: Handle,
    pub sender: Sender<Message>,
    pub finished: oneshot::Sender<Result<Outcome, Unusable>>,
}

/// Tin gửi tới luồng chạy script.
pub(crate) enum Message {
    Start(Box<Job>),
    Reply(Box<Answered>),
    /// Chỉ để đánh thức vòng lặp. Lý do dừng nằm trong [`Control`].
    Wake,
}

pub(crate) struct Answered {
    pub script: u32,
    pub id: u32,
    pub reply: Result<Reply, HostError>,
}

#[derive(Clone)]
pub(crate) struct Worker {
    pub sender: Sender<Message>,
    pub is_retired: Arc<AtomicBool>,
}

impl Worker {
    pub(crate) fn is_retired(&self) -> bool {
        self.is_retired.load(Ordering::Relaxed)
    }

    /// Script kế tiếp phải nhận môi trường mới. Script đang chạy dở ở đây thì vẫn chạy nốt.
    pub(crate) fn retire(&self) {
        self.is_retired.store(true, Ordering::Relaxed);
    }

    pub(crate) fn start(
        &self,
        messages: Receiver<Message>,
        config: Arc<EngineConfig>,
        idle_limit: Duration,
    ) -> io::Result<()> {
        let is_retired = Arc::clone(&self.is_retired);
        thread::Builder::new()
            .name("s1post-script".into())
            .stack_size(config.stack_limit + STACK_MARGIN)
            .spawn(move || {
                let worker = RetireOnDrop(is_retired);
                work(&config, messages, idle_limit, &worker.0);
            })
            .map(|_| ())
    }
}

/// Để luồng có panic thì script sau vẫn nhận được môi trường mới.
struct RetireOnDrop(Arc<AtomicBool>);

impl Drop for RetireOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

fn work(
    config: &EngineConfig,
    messages: Receiver<Message>,
    idle_limit: Duration,
    is_retired: &AtomicBool,
) {
    let shared = Rc::new(Shared {
        memory: Rc::new(Budget::new(config.memory_limit)),
        bodies: RefCell::default(),
        running: RefCell::default(),
        idle_limit,
        scripts: Cell::new(0),
        messages,
        set_aside: RefCell::default(),
    });
    let tracker = Tracker::default();
    let opened = open(config, &shared, &tracker);
    let context = match opened {
        Ok(context) => context,
        Err(error) => {
            let error = engine_error(&error.to_string());
            if let Ok(Message::Start(job)) = shared.messages.recv() {
                run::refuse(*job, error);
            }
            return;
        }
    };
    context.with(|ctx| {
        let start = prepare(&ctx, config, &shared, &tracker);
        while let Ok(message) = shared.messages.recv() {
            let Message::Start(job) = message else {
                if is_retired.load(Ordering::Relaxed) {
                    break;
                }
                // Trả lời tới muộn cho script đã xong thì không còn ai cần.
                continue;
            };
            match &start {
                Ok(start) => {
                    let stage = Stage {
                        ctx: &ctx,
                        start,
                        shared: &shared,
                        is_retired,
                    };
                    stage.run(*job);
                }
                Err(error) => {
                    is_retired.store(true, Ordering::Relaxed);
                    run::refuse(*job, error.clone());
                }
            }
            if is_retired.load(Ordering::Relaxed) {
                break;
            }
        }
    });
    // Giá trị JavaScript phải được trả lại trước khi runtime mất.
    tracker.borrow_mut().take();
}

/// Những gì mọi script trong môi trường dùng chung.
pub(crate) struct Shared {
    pub memory: Rc<Budget>,
    pub bodies: RefCell<Bodies>,
    pub idle_limit: Duration,
    /// Các script đang chạy: script sau do `runRequest` của script trước gọi, và chạy đè lên nó.
    running: RefCell<Vec<(u32, Arc<Control>)>>,
    scripts: Cell<u32>,
    messages: Receiver<Message>,
    /// Trả lời cho các script đang nằm dưới.
    set_aside: RefCell<VecDeque<Box<Answered>>>,
}

impl Shared {
    /// Script dưới bị dừng thì script trên cũng không còn ai chờ kết quả.
    pub(crate) fn stop(&self) -> Option<Stop> {
        let running = self.running.borrow();
        let ((_, current), below) = running.split_last()?;
        let is_abandoned = below.iter().any(|(_, control)| control.stop().is_some());
        if is_abandoned {
            Some(Stop::Cancelled)
        } else {
            current.stop()
        }
    }

    pub(crate) fn deadline(&self) -> Option<Instant> {
        let running = self.running.borrow();
        running.iter().filter_map(|(_, it)| it.deadline()).min()
    }

    /// Trả về số thứ tự của script.
    pub(crate) fn enter(&self, control: &Arc<Control>) -> u32 {
        let script = self.scripts.get().wrapping_add(1);
        self.scripts.set(script);
        self.running
            .borrow_mut()
            .push((script, Arc::clone(control)));
        script
    }

    pub(crate) fn leave(&self) {
        let left = self.running.borrow_mut().pop();
        if let Some((script, _)) = left {
            self.set_aside.borrow_mut().retain(|it| it.script != script);
        }
    }

    pub(crate) fn keep_body(&self, body: Bytes) -> u32 {
        let mut bodies = self.bodies.borrow_mut();
        let id = bodies.keep(body);
        self.memory.make_room(bodies.size());
        id
    }

    /// Trả lại chỗ của các script và response đã bỏ, khi chúng đủ nhiều.
    pub(crate) fn clean(&self, ctx: &Ctx, drain: impl FnOnce()) {
        let hold_too_much = self.bodies.borrow().hold_too_much();
        if !hold_too_much && !self.memory.is_worth_cleaning() {
            return;
        }
        ctx.run_gc();
        // Body được trả trong một job, nên phải chạy hết job rồi mới biết còn giữ bao nhiêu.
        drain();
        let mut bodies = self.bodies.borrow_mut();
        bodies.allow_more();
        self.memory.note_cleaned();
    }

    /// Tin kế tiếp cho script này, chờ tới `until`. `None` khi hết giờ chờ.
    pub(crate) fn receive(&self, script: u32, wait: Wait) -> Option<Message> {
        let mut set_aside = self.set_aside.borrow_mut();
        if let Some(at) = set_aside.iter().position(|it| it.script == script) {
            return set_aside.remove(at).map(Message::Reply);
        }
        let message = match wait {
            Wait::No => self.messages.try_recv().ok(),
            Wait::Until(until) => {
                let left = until.saturating_duration_since(Instant::now());
                self.messages.recv_timeout(left).ok()
            }
            Wait::Forever => self.messages.recv().ok(),
        };
        match message {
            Some(Message::Reply(answered)) if answered.script != script => {
                let running = self.running.borrow();
                if running.iter().any(|(id, _)| *id == answered.script) {
                    set_aside.push_back(answered);
                }
                Some(Message::Wake)
            }
            other => other,
        }
    }
}

pub(crate) enum Wait {
    No,
    Until(Instant),
    Forever,
}

type Tracker = Rc<RefCell<Option<Persistent<Function<'static>>>>>;

fn open(
    config: &EngineConfig,
    shared: &Rc<Shared>,
    tracker: &Tracker,
) -> rquickjs::Result<Context> {
    let runtime = Runtime::new_with_alloc(LimitedAllocator(Rc::clone(&shared.memory)))?;
    runtime.set_max_stack_size(config.stack_limit);
    let own = Rc::clone(shared);
    runtime.set_interrupt_handler(Some(Box::new(move || {
        own.memory.must_stop() || own.stop().is_some()
    })));
    let target = Rc::clone(tracker);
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
    Context::full(&runtime)
}

/// Dựng phần dùng chung cho mọi script. Trả về hàm bắt đầu một script.
fn prepare<'js>(
    ctx: &Ctx<'js>,
    config: &EngineConfig,
    shared: &Rc<Shared>,
    tracker: &Tracker,
) -> Result<Function<'js>, ScriptError> {
    let make = || -> rquickjs::Result<Function<'js>> {
        let native = native::shared(ctx, shared, &config.dynamic)?;
        let boot = assets::load(ctx, "#boot")?.ok_or(rquickjs::Error::Unknown)?;
        let module = Object::new(ctx.clone())?;
        boot.call::<_, ()>((module.clone(),))?;
        let boot: Function = module.get("exports")?;
        let hooks: Object = boot.call((native, MODULE_REGISTRY))?;
        let on_rejection: Function = hooks.get("onRejection")?;
        *tracker.borrow_mut() = Some(Persistent::save(ctx, on_rejection));
        for extension in &config.extensions {
            extension(ctx)?;
        }
        hooks.get::<_, Function>("ready")?.call::<_, ()>(())?;
        hooks.get("start")
    };
    make().catch(ctx).map_err(|error| caught(&error))
}
