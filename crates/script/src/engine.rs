use std::{
    sync::{
        Arc,
        mpsc::{self, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use tokio::{runtime::Handle, sync::oneshot};

use crate::{
    EngineConfig, Host, Outcome, Script, ScriptError,
    control::Control,
    run::{self, Job},
    session::{Message, Session},
};

/// Từ khoảng này trở lên một số hệ điều hành không cấp nổi ngăn xếp cho luồng.
const MAX_STACK: usize = 15 * 1024 * 1024;
/// Phần ngăn xếp cho mã Rust và C mà QuickJS không tính vào giới hạn của nó.
const STACK_MARGIN: usize = 1024 * 1024;
/// Riêng phần khung `pm` đã cần vài MiB.
const MIN_MEMORY: usize = 8 * 1024 * 1024;
const MIN_STACK: usize = 128 * 1024;

/// Dùng khi script không có thời hạn: đủ lâu cho script hỏi đi hỏi lại một dịch vụ, nhưng không treo mãi.
const IDLE_LIMIT: Duration = Duration::from_secs(60);

/// Chờ thêm sau thời hạn để luồng chạy script gom kết quả. Quá mức này thì nó đang kẹt trong một hàm viết bằng C
/// mà QuickJS không ngắt được, như tìm trong một mảng rất lớn.
const GRACE: Duration = Duration::from_secs(3);

/// Chạy script. Mỗi script có một context mới, nên biến toàn cục của script này không lọt sang script khác.
pub struct Engine {
    config: EngineConfig,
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
            config,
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

    /// Chạy một script tới khi mã, timer và mọi việc đang chờ đều xong.
    ///
    /// Lỗi của script nằm trong [`Outcome::error`], không làm hỏng engine. Bỏ future này thì script dừng.
    pub async fn run(&self, script: Script, host: Arc<dyn Host>) -> Outcome {
        let control = Arc::new(Control::default());
        let (sender, messages) = mpsc::channel();
        let _guard = StopOnDrop {
            control: Arc::clone(&control),
            sender: sender.clone(),
        };
        // Giữ lại bản gốc để trả về nếu luồng chạy script hỏng.
        let context = &script.context;
        let (scopes, request) = (context.scopes.clone(), context.request.clone());
        let started = Instant::now();
        let broken = |error: ScriptError| Outcome {
            scopes,
            request,
            tests: vec![],
            next_request: None,
            skip_request: false,
            visualizer: None,
            error: Some(error),
            elapsed: started.elapsed(),
        };
        let longest = script.timeout.map(|limit| limit.saturating_add(GRACE));
        let too_slow = run::timeout_error(
            &script,
            ". Nó đang kẹt trong một hàm có sẵn không ngắt được",
        );

        let config = self.config.clone();
        let idle_limit = self.idle_limit;
        let runtime = Handle::current();
        let (finished, outcome) = oneshot::channel();
        let spawned = thread::Builder::new()
            .name("s1post-script".into())
            .stack_size(config.stack_limit + STACK_MARGIN)
            .spawn(move || {
                let session = Session::new(
                    host,
                    control,
                    config.dynamic.clone(),
                    script.context.scopes.clone(),
                    runtime,
                    sender,
                );
                let outcome = run::run(Job {
                    config,
                    script,
                    session,
                    messages,
                    idle_limit,
                });
                // Không còn ai nhận nghĩa là future đã bị bỏ.
                let _ = finished.send(outcome);
            });
        match spawned {
            Err(error) => broken(run::engine_error(&format!(
                "không tạo được luồng chạy script: {error}"
            ))),
            Ok(_) => match within(longest, outcome).await {
                Some(Ok(outcome)) => outcome,
                Some(Err(_)) => broken(run::engine_error("luồng chạy script bị hỏng")),
                None => broken(too_slow),
            },
        }
    }
}

/// `None` khi quá giờ.
async fn within<T>(limit: Option<Duration>, work: impl Future<Output = T>) -> Option<T> {
    match limit {
        Some(limit) => tokio::time::timeout(limit, work).await.ok(),
        None => Some(work.await),
    }
}

struct StopOnDrop {
    control: Arc<Control>,
    sender: Sender<Message>,
}

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.control.cancel();
        // Đánh thức vòng lặp nếu nó đang chờ. Luồng đã xong thì không còn ai nhận.
        let _ = self.sender.send(Message::Cancel);
    }
}
