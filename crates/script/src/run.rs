//! Runs one script from start to end in the open environment.

use std::{
    mem,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use rquickjs::{CatchResultExt, CaughtError, Ctx, Function, Object};

use crate::{
    Outcome, Script, ScriptError,
    control::{Control, Stop},
    event_loop::EventLoop,
    native,
    session::Session,
    wire::{self, Finished},
    worker::{Job, Message, Shared, Unusable, Wait},
};

/// Where the scripts of one environment run.
#[derive(Clone, Copy)]
pub(crate) struct Stage<'a, 'js> {
    pub ctx: &'a Ctx<'js>,
    /// The JavaScript function that starts a script.
    pub start: &'a Function<'js>,
    pub shared: &'a Rc<Shared>,
    pub is_retired: &'a AtomicBool,
}

/// The result gathered from JavaScript.
struct Ending {
    finished: Finished,
    stop: Option<Stop>,
    error: Option<ScriptError>,
    /// The environment can no longer be trusted for later scripts.
    is_broken: bool,
}

impl<'js> Stage<'_, 'js> {
    pub(crate) fn run(self, job: Job) {
        let started = Instant::now();
        let Self { shared, .. } = self;
        let control = Arc::clone(&job.control);
        // A time limit too long for the clock counts as none.
        let deadline = job
            .script
            .timeout
            .and_then(|limit| started.checked_add(limit));
        control.set_deadline(deadline);
        let id = shared.enter(&control);
        let below = shared.memory.enter();
        let session = Rc::new(Session::new(id, shared, &job));

        let hooks = self.prepare(&job.script, &session);
        let was_used = id > 1 && control.stop().is_none();
        let mut result = match &hooks {
            // An earlier script broke the environment so badly that it cannot even start.
            Err(_) if was_used => Err(Unusable),
            Err(error) => Ok(Ending {
                finished: Finished::default(),
                stop: control.stop(),
                error: Some(error.clone()),
                is_broken: true,
            }),
            Ok(hooks) => Ok(self.perform(hooks, &job.script, &session)),
        };
        session.close();
        let is_clean = self.flush(&control);
        if let Ok(ending) = &mut result
            && ending.stop == Some(Stop::Skipped)
        {
            control.set_deadline(deadline);
            if self.finish_calls(&session) == Some(Stop::Timeout) {
                let hint = " while still waiting for a request called before skipRequest()";
                ending.error = Some(timeout_error(&job.script, hint));
            }
            control.allow_finish();
        }
        session.drop_calls();
        let hooks = hooks.ok();
        let has_left = hooks.as_ref().is_some_and(|hooks| {
            let leave = hooks
                .get("leave")
                .and_then(|leave: Function| leave.call::<_, ()>(()));
            leave.catch(self.ctx).is_ok()
        });
        shared.clean(self.ctx, || {
            self.flush(&control);
        });
        let is_broken = !is_clean
            || !has_left
            || !matches!(&result, Ok(ending) if !ending.is_broken)
            || self.is_full();
        let lost_globals = if is_broken {
            self.is_retired.store(true, Ordering::Relaxed);
            hooks.map_or(vec![], |hooks| self.added_globals(&hooks))
        } else {
            vec![]
        };
        shared.leave();
        shared.memory.leave(below);
        let outcome = result.map(|ending| Outcome {
            tests: control.take_tests(),
            lost_globals,
            elapsed: started.elapsed(),
            ..outcome(&job.script, &session, ending)
        });
        // Nobody waits for the result anymore.
        let _ = job.finished.send(outcome);
    }

    fn prepare(self, script: &Script, session: &Rc<Session>) -> Result<Object<'js>, ScriptError> {
        let response = script.context.response.as_ref();
        let body = response.map_or(0, |response| self.shared.keep_body(response.body.clone()));
        let make = || -> rquickjs::Result<Object<'js>> {
            let native = native::script(self.ctx, session)?;
            self.start.call((native, wire::input(script, body)))
        };
        make().catch(self.ctx).map_err(|error| caught(&error))
    }

    fn perform(self, hooks: &Object<'js>, script: &Script, session: &Rc<Session>) -> Ending {
        let event_loop = EventLoop::new(self, hooks, session);
        let stop = event_loop.run(script);
        let stopped_at = event_loop.stopped_at.take();
        session.control.allow_finish();
        self.shared.memory.finish();

        let mut finished = Finished::default();
        let mut error = None;
        if stop != Some(Stop::Cancelled) {
            let reason = stop.map_or(String::new(), |stop| {
                explain(stop, script, session, self.shared.idle_limit)
            });
            match self.finish(hooks, (reason, stop == Some(Stop::Skipped), stopped_at)) {
                Ok(changes) => finished = changes,
                Err(problem) => error = Some(problem),
            }
        }
        // Comes before every other error: when out of memory, the others are only consequences.
        let is_exhausted = self.shared.memory.is_exhausted();
        if stop == Some(Stop::Cancelled) {
            error = Some(engine_error(
                "the script was stopped along with the script waiting for it",
            ));
        } else if is_exhausted {
            error = Some(engine_error(&self.shared.memory.problem()));
        }
        Ending {
            is_broken: is_exhausted
                || error.is_some()
                || !matches!(stop, None | Some(Stop::Skipped)),
            error: error.or_else(|| finished.error()),
            finished,
            stop,
        }
    }

    fn finish(
        self,
        hooks: &Object<'js>,
        args: (String, bool, String),
    ) -> Result<Finished, ScriptError> {
        let gather = || -> rquickjs::Result<String> {
            let finish: Function = hooks.get("finish")?;
            finish.call(args)
        };
        let broken = |problem: &str| {
            engine_error(&format!(
                "could not get the script's result, usually because the script overwrote a built-in JavaScript function: {problem}"
            ))
        };
        let json = gather()
            .catch(self.ctx)
            .map_err(|error| broken(&caught(&error).message))?;
        wire::parse(&json).map_err(|error| broken(&error.to_string()))
    }

    /// A refused large block usually only breaks that script, unless globals are holding nearly all the memory.
    fn is_full(self) -> bool {
        let memory = &self.shared.memory;
        if memory.is_refused() && memory.is_crowded() {
            self.ctx.run_gc();
        }
        memory.is_refused() && memory.is_crowded()
    }

    /// The script may have broken this too; then the names cannot be listed.
    fn added_globals(self, hooks: &Object<'js>) -> Vec<String> {
        let names = hooks
            .get("addedGlobals")
            .and_then(|added: Function| added.call(()));
        names.catch(self.ctx).unwrap_or_default()
    }

    /// Waits for what the script asked for before dropping the request, such as writing logs or clearing data.
    fn finish_calls(self, session: &Session) -> Option<Stop> {
        while session.has_pending_call() {
            let stop = self.shared.stop();
            if stop.is_some() {
                return stop;
            }
            let wait = self.shared.deadline().map_or(Wait::Forever, Wait::Until);
            match self.shared.receive(session.id, wait) {
                Some(Message::Reply(answered)) => session.accept_quietly(answered.reply),
                // A script of the request `runRequest` is running.
                Some(Message::Start(job)) => self.run(*job),
                Some(Message::Wake) | None => {}
            }
        }
        None
    }

    /// Runs the remaining Promise steps so they do not spill into the next script. `false` when they will not end.
    fn flush(self, control: &Control) -> bool {
        control.allow_finish();
        while let Err(error) = self.ctx.drain_jobs() {
            // The error has to be taken out for the runtime to drop it.
            let _ = error.into_value(self.ctx);
            if control.stop().is_some() {
                return false;
            }
        }
        true
    }
}

fn outcome(script: &Script, session: &Session, ending: Ending) -> Outcome {
    let Ending {
        mut finished,
        stop,
        error,
        ..
    } = ending;
    let scopes = session.take_scopes(mem::take(&mut finished.scopes));
    let request = finished.request.take();
    Outcome {
        scopes,
        request: request.unwrap_or_else(|| script.context.request.clone()),
        tests: vec![],
        next_request: finished.next_request(),
        skip_request: stop == Some(Stop::Skipped),
        visualizer: finished.visualizer(),
        error,
        lost_globals: vec![],
        elapsed: Duration::ZERO,
    }
}

/// The answer for a script that has no environment to run in.
pub(crate) fn refuse(job: Job, error: ScriptError) {
    let _ = job
        .finished
        .send(Ok(broken(&job.script, Instant::now(), error)));
}

/// The result of a script that could not run: everything unchanged, only an error.
pub(crate) fn broken(script: &Script, started: Instant, error: ScriptError) -> Outcome {
    Outcome {
        scopes: script.context.scopes.clone(),
        request: script.context.request.clone(),
        tests: vec![],
        next_request: None,
        skip_request: false,
        visualizer: None,
        error: Some(error),
        lost_globals: vec![],
        elapsed: started.elapsed(),
    }
}

/// The explanation for the user when a script is stopped.
fn explain(stop: Stop, script: &Script, session: &Session, idle_limit: Duration) -> String {
    let name = &script.name;
    let repeats = session.timers.borrow().only_endless();
    match stop {
        Stop::Cancelled | Stop::Skipped => String::new(),
        Stop::Idle => format!(
            "script \"{name}\" had only repeating timers left, so it was stopped after {idle_limit:?}. Check for a setInterval without clearInterval"
        ),
        Stop::Timeout if repeats => {
            timeout_error(script, ". Check for a setInterval without clearInterval").message
        }
        Stop::Timeout => timeout_error(script, "").message,
    }
}

pub(crate) fn timeout_error(script: &Script, hint: &str) -> ScriptError {
    let Script { name, timeout, .. } = script;
    ScriptError {
        name: "TimeoutError".into(),
        message: format!(
            "script \"{name}\" ran for more than {:?} and was stopped{hint}",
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
