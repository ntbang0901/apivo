use std::{
    fmt, io,
    pin::pin,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

use tokio::{runtime::Handle, sync::oneshot};

use crate::{
    EngineConfig, Host, Outcome, Script, ScriptError,
    control::{Control, Rest},
    run,
    worker::{Job, Message, Unusable, Worker},
};

/// Từ khoảng này trở lên một số hệ điều hành không cấp nổi ngăn xếp cho luồng.
const MAX_STACK: usize = 15 * 1024 * 1024;
/// Phần ngăn xếp cho mã Rust và C mà QuickJS không tính vào giới hạn của nó.
pub(crate) const STACK_MARGIN: usize = 1024 * 1024;
/// Riêng phần khung `pm` đã cần vài MiB.
const MIN_MEMORY: usize = 8 * 1024 * 1024;
const MIN_STACK: usize = 128 * 1024;

/// Dùng khi script không có thời hạn: đủ lâu cho script hỏi đi hỏi lại một dịch vụ, nhưng không treo mãi.
const IDLE_LIMIT: Duration = Duration::from_secs(60);

/// Chờ thêm sau thời hạn để luồng chạy script gom kết quả. Quá mức này thì nó đang kẹt trong một hàm viết bằng C
/// mà QuickJS không ngắt được, như tìm trong một mảng rất lớn.
const GRACE: Duration = Duration::from_secs(3);

/// Cấu hình để chạy script. Mỗi lần chạy collection mở một [`Environment`] từ đây.
pub struct Engine {
    config: Arc<EngineConfig>,
    idle_limit: Duration,
}

impl Engine {
    pub fn new(mut config: EngineConfig) -> Result<Self, ScriptError> {
        if config.memory_limit < MIN_MEMORY || config.stack_limit < MIN_STACK {
            return Err(ScriptError {
                name: "RangeError".into(),
                message: format!(
                    "engine cần ít nhất {MIN_MEMORY} byte bộ nhớ và {MIN_STACK} byte ngăn xếp"
                ),
                stack: None,
            });
        }
        config.stack_limit = config.stack_limit.min(MAX_STACK - STACK_MARGIN);
        Ok(Self {
            config: Arc::new(config),
            idle_limit: IDLE_LIMIT,
        })
    }

    /// Đổi thời gian chờ trước khi dừng một script chỉ còn timer lặp mãi, như `setInterval` quên dừng.
    /// Chỉ áp dụng cho script không có [`Script::timeout`].
    #[must_use]
    pub fn with_idle_limit(mut self, limit: Duration) -> Self {
        self.idle_limit = limit;
        self
    }

    /// The environment for one run: later scripts see what earlier ones left. With a `clock`, time spent
    /// waiting for the user here does not count against the script of the environment that handed it out.
    pub fn environment_on(&self, clock: Option<&Clock>) -> Environment {
        let mut environment = self.environment();
        if let Some(clock) = clock {
            environment.rest = Arc::clone(&clock.0);
        }
        environment
    }

    /// Môi trường cho một lần chạy: script sau thấy những gì script trước để lại.
    pub fn environment(&self) -> Environment {
        Environment {
            config: Arc::clone(&self.config),
            idle_limit: self.idle_limit,
            worker: Mutex::default(),
            rest: Arc::default(),
            is_closed: AtomicBool::new(false),
        }
    }

    /// Chạy một script trong môi trường của riêng nó. Xem [`Environment::run`].
    pub async fn run(&self, script: Script, host: Arc<dyn Host>) -> Outcome {
        self.environment().run(script, host).await
    }
}

/// Môi trường JavaScript chung cho các script của một lần chạy, giống Postman: biến gán không khai báo, hàm thêm vào
/// prototype và trạng thái của thư viện còn nguyên ở script sau.
///
/// Script bị dừng vì quá giờ, kẹt hay hết bộ nhớ thì script kế tiếp nhận một môi trường mới.
pub struct Environment {
    config: Arc<EngineConfig>,
    idle_limit: Duration,
    worker: Mutex<Option<Worker>>,
    rest: Arc<Rest>,
    is_closed: AtomicBool,
}

/// The clock limiting an environment, so that another place asking the user for it can stop it.
#[derive(Clone)]
pub struct Clock(Arc<Rest>);

impl Clock {
    pub fn hold(&self) -> Hold {
        self.0.begin();
        Hold(Arc::clone(&self.0))
    }
}

impl fmt::Debug for Clock {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("Clock")
    }
}

/// Còn giữ thì thời hạn của mọi script trong môi trường đứng yên. Xem [`Environment::hold`].
pub struct Hold(Arc<Rest>);

impl Drop for Hold {
    fn drop(&mut self) {
        self.0.end();
    }
}

impl Environment {
    /// Chạy một script tới khi mã, timer và mọi việc đang chờ đều xong.
    ///
    /// Lỗi của script nằm trong [`Outcome::error`], không làm hỏng engine. Bỏ future này thì script dừng. Script gọi
    /// `pm.execution.runRequest` thì script của request kia chạy được ở đây trong lúc nó chờ.
    pub async fn run(&self, script: Script, host: Arc<dyn Host>) -> Outcome {
        let script = Arc::new(script);
        // Script trước có thể để lại một môi trường không dùng được nữa. Lần thứ hai luôn là môi trường mới.
        for _ in 0..2 {
            if let Ok(outcome) = self.attempt(&script, &host).await {
                return outcome;
            }
        }
        let error = run::engine_error("không dựng được môi trường chạy script");
        run::broken(&script, Instant::now(), error)
    }

    /// Script đang chờ người dùng trả lời, nên thời gian đó không tính là script chạy lâu.
    pub fn hold(&self) -> Hold {
        self.clock().hold()
    }

    pub fn clock(&self) -> Clock {
        Clock(Arc::clone(&self.rest))
    }

    /// Trả lại luồng và bộ nhớ của môi trường. Sau đó script nào cũng báo lỗi.
    ///
    /// Hàm còn sót trong môi trường giữ [`Host`] và cả đường gửi tin tới luồng của nó, nên luồng không tự biết
    /// là đã hết việc. Host nào giữ lại môi trường này thì phải có người gọi hàm này, vì `Drop` không tới.
    pub fn close(&self) {
        let mut current = self.worker.lock().unwrap_or_else(PoisonError::into_inner);
        self.is_closed.store(true, Ordering::Relaxed);
        if let Some(worker) = current.take() {
            worker.retire();
            let _ = worker.sender.send(Message::Wake);
        }
    }

    /// `Err` khi môi trường đang có đã hỏng từ trước nên script chưa chạy.
    async fn attempt(
        &self,
        script: &Arc<Script>,
        host: &Arc<dyn Host>,
    ) -> Result<Outcome, Unusable> {
        let started = Instant::now();
        let worker = match self.worker() {
            Ok(worker) => worker,
            Err(error) => {
                let text = format!("không tạo được luồng chạy script: {error}");
                return Ok(run::broken(script, started, run::engine_error(&text)));
            }
        };
        let control = Arc::new(Control::new(Arc::clone(&self.rest)));
        let _guard = StopOnDrop {
            control: Arc::clone(&control),
            sender: worker.sender.clone(),
        };
        let longest = script.timeout.map(|limit| limit.saturating_add(GRACE));
        let (finished, outcome) = oneshot::channel();
        let job = Job {
            script: Arc::clone(script),
            host: Arc::clone(host),
            control: Arc::clone(&control),
            runtime: Handle::current(),
            sender: worker.sender.clone(),
            finished,
        };
        // Luồng đã mất thì `finished` cũng mất theo, và lỗi hiện ra ở dưới.
        let _ = worker.sender.send(Message::Start(Box::new(job)));
        let problem = match within(longest, &self.rest, outcome).await {
            Some(Ok(result)) => return result,
            Some(Err(_)) => run::engine_error("luồng chạy script bị hỏng"),
            None => {
                run::timeout_error(script, ". Nó đang kẹt trong một hàm có sẵn không ngắt được")
            }
        };
        worker.retire();
        Ok(Outcome {
            tests: control.take_tests(),
            ..run::broken(script, started, problem)
        })
    }

    fn worker(&self) -> io::Result<Worker> {
        let mut current = self.worker.lock().unwrap_or_else(PoisonError::into_inner);
        if self.is_closed.load(Ordering::Relaxed) {
            return Err(io::Error::other("lần chạy đã kết thúc"));
        }
        if let Some(worker) = current.as_ref().filter(|worker| !worker.is_retired()) {
            return Ok(worker.clone());
        }
        let (sender, messages) = mpsc::channel();
        let worker = Worker {
            sender,
            is_retired: Arc::new(AtomicBool::new(false)),
        };
        worker.start(messages, Arc::clone(&self.config), self.idle_limit)?;
        *current = Some(worker.clone());
        Ok(worker)
    }
}

impl Drop for Environment {
    fn drop(&mut self) {
        self.close();
    }
}

/// `None` khi quá giờ.
async fn within<T>(
    limit: Option<Duration>,
    rest: &Rest,
    work: impl Future<Output = T>,
) -> Option<T> {
    let Some(limit) = limit else {
        return Some(work.await);
    };
    let mut work = pin!(work);
    let (started, rested) = (Instant::now(), rest.total());
    loop {
        let left = limit
            .saturating_add(rest.total().saturating_sub(rested))
            .saturating_sub(started.elapsed());
        if left.is_zero() {
            return None;
        }
        if let Ok(result) = tokio::time::timeout(left, work.as_mut()).await {
            return Some(result);
        }
    }
}

struct StopOnDrop {
    control: Arc<Control>,
    sender: mpsc::Sender<Message>,
}

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.control.cancel();
        // Đánh thức vòng lặp nếu nó đang chờ. Luồng đã xong thì không còn ai nhận.
        let _ = self.sender.send(Message::Wake);
    }
}
