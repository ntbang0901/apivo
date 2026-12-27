//! Cấp phát bộ nhớ cho QuickJS, có giới hạn riêng cho từng môi trường.
//!
//! QuickJS cũng có giới hạn riêng, nhưng hết bộ nhớ tới mức không tạo nổi object lỗi thì nó ném ra `null`,
//! không phân biệt được với `throw null` của người dùng. Tự giữ giới hạn thì biết được chuyện đó đã xảy ra.
//!
//! Mỗi vùng nhớ có một phần đầu ghi cỡ của cả vùng, vì QuickJS trả vùng nhớ mà không nói cỡ.
#![allow(unsafe_code)] // `Allocator` là trait unsafe. Mã unsafe của crate về bộ nhớ chỉ nằm ở đây.

use std::{
    alloc::{self, Layout},
    cell::Cell,
    ptr,
    rc::Rc,
};

use rquickjs::allocator::Allocator;

/// Vùng lớn hơn mức này bị từ chối thì QuickJS vẫn còn chỗ để báo lỗi như thường.
const SMALL: usize = 64 * 1024;

/// Phần được vượt thêm khi đã chạm giới hạn, chỉ cho vùng nhỏ. Nhiều chỗ trong QuickJS đọc con trỏ null hoặc
/// gọi abort khi một lần cấp phát nhỏ bị từ chối, nên script được dừng bằng hàm ngắt thay vì bằng con trỏ null.
const RESERVE: usize = 128 * 1024 * 1024;

/// Bộ nhớ cho thêm khi gom kết quả, để script đã dùng hết phần của nó vẫn báo được lỗi.
const FINISH_MEMORY: usize = 64 * 1024 * 1024;

/// Đọc một response JSON thành object thì tốn chừng này lần số byte của nó.
const ROOM_PER_BODY_BYTE: usize = 24;

/// Dưới mức này thì rác của các script trước chưa đáng để dọn sớm.
const MIN_GARBAGE: usize = 32 * 1024 * 1024;

/// Từ cỡ này trở lên thì xin thẳng hệ điều hành và trả lại ngay khi xong. `malloc` của macOS giữ các vùng lớn
/// đã trả và ít khi dùng lại được, nên chạy liên tiếp script đọc response vài MB thì tiến trình phình dần tới
/// hàng trăm MB, có khi vài GB.
const LARGE: usize = 256 * 1024;

/// Hệ điều hành cấp bộ nhớ theo trang; 16 KB là trang của Apple silicon và chia hết cho trang 4 KB của máy khác.
const PAGE: usize = 16 * 1024;

/// Dài bằng mức căn chỉnh, để phần giao cho QuickJS vẫn thẳng hàng.
const HEADER: usize = 16;

pub(crate) struct Budget {
    used: Cell<usize>,
    /// Giới hạn trong cấu hình.
    base: usize,
    limit: Cell<usize>,
    /// Phần còn dùng sau lần dọn rác gần nhất.
    kept: Cell<usize>,
    state: Cell<State>,
}

/// Phần của riêng script đang chạy.
#[derive(Clone, Copy, Default)]
pub(crate) struct State {
    is_exhausted: bool,
    /// Có một vùng lớn bị từ chối.
    is_refused: bool,
    /// Phần đã dùng lúc script bắt đầu.
    before: usize,
    must_stop: bool,
    is_finishing: bool,
}

impl Budget {
    pub(crate) fn new(limit: usize) -> Self {
        Self {
            used: Cell::new(0),
            base: limit,
            limit: Cell::new(limit),
            kept: Cell::new(0),
            state: Cell::default(),
        }
    }

    /// Bắt đầu một script. Trả về trạng thái của script nằm dưới để đưa lại cho [`Self::leave`].
    pub(crate) fn enter(&self) -> State {
        self.state.replace(State {
            before: self.used.get(),
            ..State::default()
        })
    }

    pub(crate) fn leave(&self, below: State) {
        self.state.set(below);
    }

    /// Đã dùng quá giới hạn.
    pub(crate) fn is_exhausted(&self) -> bool {
        self.state.get().is_exhausted
    }

    /// Script phải bị ngắt ngay.
    pub(crate) fn must_stop(&self) -> bool {
        self.state.get().must_stop
    }

    /// Script đã dừng, chỉ còn gom kết quả.
    pub(crate) fn finish(&self) {
        self.state.set(State {
            must_stop: false,
            is_finishing: true,
            ..self.state.get()
        });
    }

    /// Response càng lớn thì script cần càng nhiều chỗ để đọc nó. Không giảm lại, vì script có thể đã cất phần đọc
    /// được vào biến toàn cục cho script sau.
    pub(crate) fn make_room(&self, body_bytes: usize) {
        let room = body_bytes.saturating_mul(ROOM_PER_BODY_BYTE);
        let limit = self.base.saturating_add(room);
        self.limit.set(self.limit.get().max(limit));
    }

    /// Câu lỗi khi hết bộ nhớ.
    pub(crate) fn problem(&self) -> String {
        let limit = self.limit.get();
        let is_shared = self.state.get().before > limit / 4;
        let whose = if is_shared {
            ", tính cả biến toàn cục các script trước để lại"
        } else {
            ""
        };
        format!(
            "script dùng quá giới hạn bộ nhớ ({} MB){whose}",
            limit / (1024 * 1024)
        )
    }

    pub(crate) fn is_refused(&self) -> bool {
        self.state.get().is_refused
    }

    /// Phần còn trống ít tới mức script sau dễ hỏng dù nó không dùng gì đáng kể.
    pub(crate) fn is_crowded(&self) -> bool {
        self.used.get() > self.limit.get() / 2
    }

    /// Phần lớn bộ nhớ đang dùng có thể là rác của các script đã xong.
    pub(crate) fn is_worth_cleaning(&self) -> bool {
        self.used.get() > MIN_GARBAGE.max(self.kept.get().saturating_mul(2))
    }

    pub(crate) fn note_cleaned(&self) {
        self.kept.set(self.used.get());
    }

    fn allows(&self, more: usize) -> bool {
        let Some(total) = self.used.get().checked_add(more) else {
            return false;
        };
        let state = self.state.get();
        let extra = if state.is_finishing { FINISH_MEMORY } else { 0 };
        let limit = self.limit.get().saturating_add(extra);
        if total <= limit {
            return true;
        }
        if more > SMALL {
            self.state.set(State {
                is_refused: true,
                ..state
            });
            return false;
        }
        self.state.set(State {
            is_exhausted: true,
            must_stop: !state.is_finishing,
            ..state
        });
        total <= limit.saturating_add(RESERVE)
    }

    fn change(&self, before: usize, after: usize) {
        self.used
            .set(self.used.get().saturating_sub(before) + after);
    }
}

pub(crate) struct LimitedAllocator(pub Rc<Budget>);

impl LimitedAllocator {
    fn obtain(&self, size: usize, is_zeroed: bool) -> *mut u8 {
        if !self.0.allows(size) {
            return ptr::null_mut();
        }
        let Some((total, layout)) = plan(size) else {
            return ptr::null_mut();
        };
        // SAFETY: `layout` luôn có ít nhất phần đầu, nên cỡ khác 0 và chỗ ghi nằm trong vùng vừa cấp.
        unsafe {
            let start = if total >= LARGE {
                system::take(total)
            } else if is_zeroed {
                alloc::alloc_zeroed(layout)
            } else {
                alloc::alloc(layout)
            };
            self.0.change(0, if start.is_null() { 0 } else { total });
            label(start, total)
        }
    }
}

/// Cỡ của cả vùng để chứa được `size` byte, kể cả phần đầu.
fn plan(size: usize) -> Option<(usize, Layout)> {
    let total = size.checked_add(HEADER)?;
    let step = if total >= LARGE { PAGE } else { HEADER };
    let total = total.checked_next_multiple_of(step)?;
    Some((total, Layout::from_size_align(total, HEADER).ok()?))
}

/// Ghi cỡ vào phần đầu và trả về phần giao cho QuickJS.
///
/// # Safety
/// `start` là null hoặc đầu một vùng dài `total` byte, `total` không nhỏ hơn `HEADER`.
unsafe fn label(start: *mut u8, total: usize) -> *mut u8 {
    if start.is_null() {
        return start;
    }
    // SAFETY: xem điều kiện của hàm.
    unsafe {
        start.cast::<usize>().write(total);
        start.add(HEADER)
    }
}

/// Đầu vùng và cỡ của cả vùng.
///
/// # Safety
/// `at` là giá trị khác null mà `label` đã trả về và chưa bị giải phóng.
unsafe fn region(at: *mut u8) -> (*mut u8, usize) {
    // SAFETY: xem điều kiện của hàm.
    unsafe {
        let start = at.sub(HEADER);
        (start, start.cast::<usize>().read())
    }
}

// SAFETY: mọi vùng nhớ đều đi qua `label`, có cỡ ít nhất bằng cỡ được xin và căn chỉnh 16 byte.
unsafe impl Allocator for LimitedAllocator {
    fn alloc(&mut self, size: usize) -> *mut u8 {
        self.obtain(size, false)
    }

    fn calloc(&mut self, count: usize, size: usize) -> *mut u8 {
        self.obtain(count.saturating_mul(size), true)
    }

    unsafe fn dealloc(&mut self, at: *mut u8) {
        // SAFETY: QuickJS chỉ trả vùng nhớ đã nhận từ đây. `layout` giống hệt lúc xin.
        unsafe {
            let (start, total) = region(at);
            if total >= LARGE {
                system::give_back(start, total);
            } else {
                alloc::dealloc(start, Layout::from_size_align_unchecked(total, HEADER));
            }
            self.0.change(total, 0);
        }
    }

    unsafe fn realloc(&mut self, at: *mut u8, size: usize) -> *mut u8 {
        // SAFETY: như `dealloc`. Cấp lại không được thì vùng cũ còn nguyên, nên số đếm cũng giữ nguyên.
        unsafe {
            let (start, before) = region(at);
            let Some((total, _)) = plan(size) else {
                return ptr::null_mut();
            };
            if total == before {
                return at;
            }
            if before < LARGE && total < LARGE {
                if !self.0.allows(total.saturating_sub(before)) {
                    return ptr::null_mut();
                }
                let layout = Layout::from_size_align_unchecked(before, HEADER);
                let moved = alloc::realloc(start, layout, total);
                if !moved.is_null() {
                    self.0.change(before, total);
                }
                return label(moved, total);
            }
            let moved = self.obtain(size, false);
            if !moved.is_null() {
                ptr::copy_nonoverlapping(at, moved, before.min(total) - HEADER);
                self.dealloc(at);
            }
            moved
        }
    }

    unsafe fn usable_size(at: *mut u8) -> usize {
        // SAFETY: như `dealloc`.
        unsafe { region(at).1 - HEADER }
    }
}

#[cfg(unix)]
mod system {
    use std::ptr;

    /// Bộ nhớ mới, toàn số 0; null nếu không còn.
    pub(super) fn take(size: usize) -> *mut u8 {
        // SAFETY: vùng mới do hệ điều hành chọn chỗ, không đè lên vùng nào.
        let at = unsafe {
            libc::mmap(
                ptr::null_mut(),
                size,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_PRIVATE | libc::MAP_ANON,
                -1,
                0,
            )
        };
        if at == libc::MAP_FAILED {
            return ptr::null_mut();
        }
        at.cast()
    }

    /// # Safety
    /// `at` và `size` là của một vùng `take` đã cấp, chưa trả, và không ai dùng nữa.
    pub(super) unsafe fn give_back(at: *mut u8, size: usize) {
        // SAFETY: xem điều kiện của hàm. Chỉ hỏng khi tham số sai, nên không có gì để xử lý.
        unsafe { libc::munmap(at.cast(), size) };
    }
}

/// The Windows heap already hands blocks this large straight to the system and returns them on free.
#[cfg(not(unix))]
mod system {
    use std::alloc::{self, Layout};

    /// Zeroed memory, null when there is none left.
    pub(super) fn take(size: usize) -> *mut u8 {
        match Layout::from_size_align(size, super::HEADER) {
            // SAFETY: only blocks of `LARGE` bytes or more come here, so the size is never 0.
            Ok(layout) => unsafe { alloc::alloc_zeroed(layout) },
            Err(_) => std::ptr::null_mut(),
        }
    }

    /// # Safety
    /// `at` and `size` belong to a block from `take` that is not freed yet and no longer used.
    pub(super) unsafe fn give_back(at: *mut u8, size: usize) {
        // SAFETY: the same layout as in `take`.
        unsafe { alloc::dealloc(at, Layout::from_size_align_unchecked(size, super::HEADER)) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vừa khít hai bên ranh giới giữa vùng nhỏ và vùng lớn.
    const SIZES: [usize; 7] = [
        1,
        17,
        LARGE - HEADER - 1,
        LARGE - HEADER,
        LARGE - HEADER + 1,
        3 * LARGE,
        100,
    ];

    fn allocator(limit: usize) -> LimitedAllocator {
        LimitedAllocator(Rc::new(Budget::new(limit)))
    }

    #[test]
    fn content_survives_moving_between_small_and_large_blocks() {
        let mut allocator = allocator(usize::MAX);
        let mut at = allocator.calloc(1, 1);
        let mut filled = 1;
        for size in SIZES {
            // SAFETY: `at` là vùng đang dùng, và chỉ đọc ghi trong `size` byte vừa xin.
            unsafe {
                at = allocator.realloc(at, size);
                assert!(LimitedAllocator::usable_size(at) >= size);
                assert_eq!(at.align_offset(HEADER), 0);
                let content = std::slice::from_raw_parts_mut(at, size);
                let kept = filled.min(size);
                assert!(content[1..kept].iter().all(|byte| *byte == 7), "{size}");
                content.fill(7);
            }
            filled = size;
        }
        // SAFETY: trả đúng vùng đang dùng, một lần.
        unsafe { allocator.dealloc(at) };
        assert_eq!(allocator.0.used.get(), 0);
    }

    #[test]
    fn small_blocks_past_the_limit_are_given_but_stop_the_script() {
        let mut allocator = allocator(1000);
        assert!(allocator.alloc(10 * LARGE).is_null());
        assert!(allocator.alloc(usize::MAX).is_null());
        assert!(!allocator.0.is_exhausted());
        let at = allocator.alloc(1001);
        assert!(!at.is_null());
        assert!(allocator.0.is_exhausted() && allocator.0.must_stop());

        let below = allocator.0.enter();
        assert!(!allocator.0.is_exhausted(), "script sau tính lại từ đầu");
        allocator.0.leave(below);
        allocator.0.finish();
        assert!(allocator.0.is_exhausted() && !allocator.0.must_stop());
        // SAFETY: trả đúng vùng vừa nhận, một lần.
        unsafe { allocator.dealloc(at) };
        assert_eq!(allocator.0.used.get(), 0);
    }
}
