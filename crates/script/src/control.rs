//! Phần dùng chung giữa luồng chạy script và nơi chờ kết quả: khi nào phải dừng, và các test đã có kết quả.

use std::{
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use crate::TestResult;

/// Đủ để gom kết quả sau khi script bị dừng, mà vẫn chặn được getter của người dùng chạy mãi ở bước này.
const FINISH_TIME: Duration = Duration::from_secs(1);

#[derive(Default)]
pub(crate) struct Control {
    cancelled: AtomicBool,
    skipped: AtomicBool,
    deadline: Mutex<Option<Instant>>,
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
    pub(crate) fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    pub(crate) fn skip(&self) {
        self.skipped.store(true, Ordering::Relaxed);
    }

    pub(crate) fn set_deadline(&self, deadline: Option<Instant>) {
        *self.deadline.lock().unwrap_or_else(PoisonError::into_inner) = deadline;
    }

    pub(crate) fn deadline(&self) -> Option<Instant> {
        *self.deadline.lock().unwrap_or_else(PoisonError::into_inner)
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
