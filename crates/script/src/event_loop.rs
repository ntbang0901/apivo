//! Vòng lặp sự kiện: chạy hết job của Promise, rồi chờ timer gần nhất hoặc trả lời từ bên ngoài.

use std::{
    cell::RefCell,
    sync::mpsc::Receiver,
    time::{Duration, Instant},
};

use rquickjs::{Ctx, Exception, Function, Object, Value, context::EvalOptions, function::IntoArgs};

use crate::{
    Script,
    control::Stop,
    session::{Message, Session},
    wire,
};

pub(crate) struct EventLoop<'a, 'js> {
    ctx: &'a Ctx<'js>,
    hooks: &'a Object<'js>,
    session: &'a Session,
    messages: &'a Receiver<Message>,
    idle_limit: Duration,
    /// Stack trace ở chỗ script đang chạy khi bị ngắt.
    pub stopped_at: RefCell<String>,
}

impl<'a, 'js> EventLoop<'a, 'js> {
    pub(crate) fn new(
        ctx: &'a Ctx<'js>,
        hooks: &'a Object<'js>,
        session: &'a Session,
        messages: &'a Receiver<Message>,
        idle_limit: Duration,
    ) -> Self {
        Self {
            ctx,
            hooks,
            session,
            messages,
            idle_limit,
            stopped_at: RefCell::default(),
        }
    }

    /// Chạy tới khi không còn gì để chờ. Trả về lý do khi script bị dừng giữa chừng.
    pub(crate) fn run(&self, script: &Script) -> Option<Stop> {
        self.start(script);
        // Lúc bắt đầu chỉ còn timer tự lặp. Có thời hạn do người dùng đặt thì không cần tới nó.
        let mut idle_since = None;
        loop {
            self.drain_jobs();
            if let Some(stop) = self.session.control.stop() {
                return Some(stop);
            }
            self.call("reportRejections", ());

            if let Ok(message) = self.messages.try_recv() {
                self.accept(message);
                continue;
            }
            let has_call = self.session.has_pending_call();
            if script.timeout.is_none() && !has_call && self.session.timers.borrow().only_endless()
            {
                let since = *idle_since.get_or_insert_with(Instant::now);
                if since.elapsed() >= self.idle_limit {
                    return Some(Stop::Idle);
                }
            } else {
                idle_since = None;
            }
            // Mượn `timers` xong phải trả ngay, vì hàm của người dùng có thể đặt timer mới.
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
                self.session.control.deadline(),
                idle_since.map(|since| since + self.idle_limit),
            ];
            self.wait(wake.into_iter().flatten().min());
        }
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
        self.ctx.eval_with_options(wrapped, options)
    }

    fn start(&self, script: &Script) {
        match self.compile(script, wire::WRAP_END) {
            Ok(run) => self.call("run", (run,)),
            Err(_) => {
                let error = self.ctx.catch();
                self.call("fail", (error, self.has_extra_brace(script)));
            }
        }
    }

    /// Dấu `}` thừa đóng luôn hàm bọc, nên QuickJS lại báo sai ở mã bọc phía sau. Bỏ dấu `}` của mã bọc mà
    /// biên dịch được thì đúng là script thừa một dấu.
    fn has_extra_brace(&self, script: &Script) -> bool {
        let is_function = self.compile(script, "\n)").is_ok();
        self.ctx.catch();
        is_function
    }

    fn drain_jobs(&self) {
        while let Err(error) = self.ctx.drain_jobs() {
            let Ok(error) = error.into_value(self.ctx) else {
                continue;
            };
            if self.session.control.stop().is_some() {
                self.note_place(&error);
                return;
            }
            self.call("report", (error,));
        }
    }

    fn accept(&self, message: Message) {
        // Tin `Cancel` chỉ để đánh thức; đầu vòng lặp sẽ thấy lý do dừng.
        if let Message::Reply { id, reply } = message {
            let (ok, json) = self.session.accept(reply);
            self.call("settle", (id, ok, json));
            if self.session.holds_too_much() {
                self.ctx.run_gc();
                // Body được trả trong một job, nên phải chạy hết job rồi mới biết còn giữ bao nhiêu.
                self.drain_jobs();
                self.session.allow_more_bodies();
            }
        }
    }

    fn wait(&self, until: Option<Instant>) {
        let message = match until {
            None => self.messages.recv().ok(),
            Some(until) => {
                let left = until.saturating_duration_since(Instant::now());
                self.messages.recv_timeout(left).ok()
            }
        };
        if let Some(message) = message {
            self.accept(message);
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
        // Lỗi của script đã được JavaScript bắt lại. Tới đây chỉ còn trường hợp bị ngắt, hoặc hết bộ nhớ ngay
        // trong lúc báo lỗi; `finish` có thêm bộ nhớ nên báo lại được.
        let error = self.ctx.catch();
        if self.session.control.stop().is_some() {
            self.note_place(&error);
        } else {
            let kept = self
                .hooks
                .get("remember")
                .and_then(|remember: Function| remember.call::<_, ()>((error,)));
            // Chỉ hỏng khi hết sạch bộ nhớ, mà chuyện đó thì `Budget` đã ghi lại.
            if kept.is_err() {
                self.ctx.catch();
            }
        }
    }

    fn note_place(&self, error: &Value<'js>) {
        if let Some(stack) = error.as_exception().and_then(Exception::stack) {
            self.stopped_at.replace(stack);
        }
    }
}
