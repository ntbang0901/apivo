//! Phần dùng chung giữa luồng chạy script và nơi chờ kết quả: khi nào phải dừng, và các test đã có kết quả.

use std::{
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use crate::TestResult;

/// Đủ để gom kết quả sau khi script bị dừng, mà vẫn chặn được getter của người dùng chạy mãi ở bước này.
const FINISH_TIME: Duration = Duration::from_secs(1);

/// Khoảng thời gian script đứng chờ người dùng trả lời. Không tính vào thời hạn của script.
#[derive(Default)]
pub(crate) struct Rest(Mutex<Resting>);

#[derive(Default)]
struct Resting {
    /// Số việc đang chờ người dùng.
    count: u32,
    since: Option<Instant>,
    total: Duration,
}

impl Rest {
    pub(crate) fn begin(&self) {
        let mut rest = self.lock();
        rest.count += 1;
        rest.since.get_or_insert_with(Instant::now);
    }

    pub(crate) fn end(&self) {
        let mut rest = self.lock();
        rest.count = rest.count.saturating_sub(1);
        if rest.count == 0
            && let Some(since) = rest.since.take()
        {
            rest.total += since.elapsed();
        }
    }

    /// Tính cả lần đang chờ dở.
    pub(crate) fn total(&self) -> Duration {
        let rest = self.lock();
        rest.total + rest.since.map_or(Duration::ZERO, |since| since.elapsed())
    }

    fn lock(&self) -> MutexGuard<'_, Resting> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub(crate) struct Control {
    cancelled: AtomicBool,
    skipped: AtomicBool,
    /// Kèm số thời gian đã nghỉ lúc đặt thời hạn, để về sau chỉ cộng thêm phần nghỉ mới.
    deadline: Mutex<Option<(Instant, Duration)>>,
    rest: Arc<Rest>,
    /// Kèm chỗ đứng trong báo cáo. Để ở đây thì luồng kẹt trong một hàm có sẵn cũng không làm mất test đã chạy.
    tests: Mutex<Vec<(u32, TestResult)>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stop {
    /// Không còn ai chờ kết quả.
    Cancelled,
    /// `pm.execution.skipRequest()`.
    Skipped,
    Timeout,
    /// Chỉ còn timer tự lặp.
    Idle,
}

impl Control {
    pub(crate) fn new(rest: Arc<Rest>) -> Self {
        Self {
            cancelled: AtomicBool::default(),
            skipped: AtomicBool::default(),
            deadline: Mutex::default(),
            rest,
            tests: Mutex::default(),
        }
    }

    pub(crate) fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    pub(crate) fn skip(&self) {
        self.skipped.store(true, Ordering::Relaxed);
    }

    pub(crate) fn set_deadline(&self, deadline: Option<Instant>) {
        let rested = self.rest.total();
        *self.deadline.lock().unwrap_or_else(PoisonError::into_inner) =
            deadline.map(|deadline| (deadline, rested));
    }

    pub(crate) fn deadline(&self) -> Option<Instant> {
        let (deadline, rested) = (*self.deadline.lock().unwrap_or_else(PoisonError::into_inner))?;
        let more = self.rest.total().saturating_sub(rested);
        Some(deadline.checked_add(more).unwrap_or(deadline))
    }

    pub(crate) fn stop(&self) -> Option<Stop> {
        if self.cancelled.load(Ordering::Relaxed) {
            Some(Stop::Cancelled)
        } else if self.skipped.load(Ordering::Relaxed) {
            Some(Stop::Skipped)
        } else if self
            .deadline()
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            Some(Stop::Timeout)
        } else {
            None
        }
    }

    pub(crate) fn add_test(&self, place: u32, result: TestResult) {
        self.tests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((place, result));
    }

    /// Các test đã có kết quả, theo thứ tự trong báo cáo.
    pub(crate) fn take_tests(&self) -> Vec<TestResult> {
        let mut tests =
            std::mem::take(&mut *self.tests.lock().unwrap_or_else(PoisonError::into_inner));
        tests.sort_by_key(|(place, _)| *place);
        tests.into_iter().map(|(_, test)| test).collect()
    }

    /// Cho JavaScript chạy thêm một chút để gom kết quả.
    pub(crate) fn allow_finish(&self) {
        self.skipped.store(false, Ordering::Relaxed);
        self.set_deadline(Some(Instant::now() + FINISH_TIME));
    }
}
