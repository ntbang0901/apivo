//! The event loop: runs all Promise jobs, then waits for the nearest timer or an answer from outside.

use std::{cell::RefCell, time::Instant};

use rquickjs::{Exception, Function, Object, Value, context::EvalOptions, function::IntoArgs};

use crate::{
    Script,
    control::Stop,
    run::Stage,
    session::Session,
    wire,
    worker::{Answered, Message, Wait},
};

pub(crate) struct EventLoop<'a, 'js> {
    stage: Stage<'a, 'js>,
    hooks: &'a Object<'js>,
    session: &'a Session,
    /// The stack trace where the script was running when interrupted.
    pub stopped_at: RefCell<String>,
}

impl<'a, 'js> EventLoop<'a, 'js> {
    pub(crate) fn new(stage: Stage<'a, 'js>, hooks: &'a Object<'js>, session: &'a Session) -> Self {
        Self {
            stage,
            hooks,
            session,
            stopped_at: RefCell::default(),
        }
    }

    /// Runs until there is nothing left to wait for. Returns the reason when the script is stopped midway. Running out
    /// of memory stops it too, and `Budget` has recorded that.
    pub(crate) fn run(&self, script: &Script) -> Option<Stop> {
        self.start(script);
        let shared = self.stage.shared;
        let idle_limit = shared.idle_limit;
        // At the start only repeating timers are left. With a time limit set by the user this is not needed.
        let mut idle_since = None;
        loop {
            self.drain_jobs();
            if self.is_stopped() {
                return shared.stop();
            }
            self.call("reportRejections", ());

            if let Some(message) = shared.receive(self.session.id, Wait::No) {
                self.accept(message);
                continue;
            }
            let has_call = self.session.has_pending_call();
            if script.timeout.is_none() && !has_call && self.session.timers.borrow().only_endless()
            {
                let since = *idle_since.get_or_insert_with(Instant::now);
                if since.elapsed() >= idle_limit {
                    return Some(Stop::Idle);
                }
            } else {
                idle_since = None;
            }
            // Release the borrow of `timers` right away, because the user's function may set a new timer.
            let due = self.session.timers.borrow_mut().pop_due();
            if let Some(id) = due {
                self.call("fire", (id,));
                continue;
            }
            let only_background = self.session.timers.borrow().only_background();
            if only_background && !has_call && !self.is_unfinished() {
                return None;
            }
            let next_timer = self.session.timers.borrow().next_due();
            if next_timer.is_none() && !has_call {
                return None;
            }
            let wake = [
                next_timer,
                shared.deadline(),
                idle_since.map(|since| since + idle_limit),
            ];
            let wait = wake.into_iter().flatten().min();
            let wait = wait.map_or(Wait::Forever, Wait::Until);
            if let Some(message) = shared.receive(self.session.id, wait) {
                self.accept(message);
            }
        }
    }

    fn is_stopped(&self) -> bool {
        self.stage.shared.memory.must_stop() || self.stage.shared.stop().is_some()
    }

    fn is_unfinished(&self) -> bool {
        self.hooks
            .get("isUnfinished")
            .and_then(|hook: Function| hook.call(()))
            .unwrap_or_default()
    }

    fn compile(&self, script: &Script, end: &str) -> rquickjs::Result<Function<'js>> {
        let mut options = EvalOptions::default();
        options.strict = false;
        options.filename = Some(wire::file_name(script));
        let wrapped = format!("{}{}{end}", wire::WRAP_START, script.source);
        self.stage.ctx.eval_with_options(wrapped, options)
    }

    fn start(&self, script: &Script) {
        match self.compile(script, wire::WRAP_END) {
            Ok(run) => self.call("run", (run,)),
            Err(_) => {
                let error = self.stage.ctx.catch();
                self.call("fail", (error, self.has_extra_brace(script)));
            }
        }
    }

    /// A stray `}` closes the wrapper function, so QuickJS reports the error in the wrapper code after it. When it
    /// compiles with the wrapper's `}` removed, the script really has one brace too many.
    fn has_extra_brace(&self, script: &Script) -> bool {
        let is_function = self.compile(script, wire::WRAP_END_SHORT).is_ok();
        self.stage.ctx.catch();
        is_function
    }

    fn drain_jobs(&self) {
        // The interrupt handler is only asked after many steps, so short jobs run to the end even when stopped.
        if self.is_stopped() {
            return;
        }
        while let Err(error) = self.stage.ctx.drain_jobs() {
            let Ok(error) = error.into_value(self.stage.ctx) else {
                continue;
            };
            if self.is_stopped() {
                self.note_place(&error);
                return;
            }
            self.call("report", (error,));
        }
    }

    fn accept(&self, message: Message) {
        match message {
            Message::Reply(answered) => {
                let Answered { id, reply, .. } = *answered;
                let (ok, json) = self.session.accept(reply);
                self.call("settle", (id, ok, json));
                self.stage
                    .shared
                    .clean(self.stage.ctx, || self.drain_jobs());
            }
            // This script is waiting for `runRequest`, and this is that request's script.
            Message::Start(job) => self.stage.run(*job),
            // Only to wake up; the top of the loop sees the stop reason.
            Message::Wake => {}
        }
    }

    fn call<A: IntoArgs<'js>>(&self, hook: &str, args: A) {
        let result = self
            .hooks
            .get(hook)
            .and_then(|hook: Function| hook.call::<_, ()>(args));
        if result.is_ok() {
            return;
        }
        // JavaScript has already caught the script's errors. What is left is an interrupt, or running out of memory while
        // reporting the error; `finish` has extra memory so it can report again.
        let error = self.stage.ctx.catch();
        if self.is_stopped() {
            self.note_place(&error);
        } else {
            let kept = self
                .hooks
                .get("remember")
                .and_then(|remember: Function| remember.call::<_, ()>((error,)));
            // Only fails when memory is completely gone, which `Budget` has recorded.
            if kept.is_err() {
                self.stage.ctx.catch();
            }
        }
    }

    fn note_place(&self, error: &Value<'js>) {
        if let Some(stack) = error.as_exception().and_then(Exception::stack) {
            self.stopped_at.replace(stack);
        }
    }
}
