//! Cấp phát bộ nhớ cho QuickJS, có giới hạn riêng cho từng script.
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

/// Từ cỡ này trở lên thì xin thẳng hệ điều hành và trả lại ngay khi xong. `malloc` của macOS giữ các vùng lớn
/// đã trả và ít khi dùng lại được, nên chạy liên tiếp script đọc response vài MB thì tiến trình phình dần tới
/// hàng trăm MB, có khi vài GB.
const LARGE: usize = 256 * 1024;

/// Hệ điều hành cấp bộ nhớ theo trang; 16 KB là trang của Apple silicon và chia hết cho trang 4 KB của máy khác.
const PAGE: usize = 16 * 1024;

/// Dài bằng mức căn chỉnh, để phần giao cho QuickJS vẫn thẳng hàng.
const HEADER: usize = 16;

#[derive(Default)]
pub(crate) struct Budget {
    used: Cell<usize>,
    limit: Cell<usize>,
    is_exhausted: Cell<bool>,
}

impl Budget {
    pub(crate) fn set_limit(&self, limit: usize) {
        self.limit.set(limit);
    }

    /// Từng hết sạch bộ nhớ, tới một object nhỏ cũng không tạo được.
    pub(crate) fn is_exhausted(&self) -> bool {
        self.is_exhausted.get()
    }

    fn allows(&self, more: usize) -> bool {
        let is_allowed = self
            .used
            .get()
            .checked_add(more)
            .is_some_and(|total| total <= self.limit.get());
        if !is_allowed && more <= SMALL {
            self.is_exhausted.set(true);
        }
        is_allowed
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
        let budget = Rc::<Budget>::default();
        budget.set_limit(limit);
        LimitedAllocator(budget)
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
    fn only_a_refused_small_block_means_exhausted() {
        let mut allocator = allocator(1000);
        assert!(allocator.alloc(10 * LARGE).is_null());
        assert!(allocator.alloc(usize::MAX).is_null());
        assert!(!allocator.0.is_exhausted());
        assert!(allocator.alloc(1001).is_null());
        assert!(allocator.0.is_exhausted());
        assert_eq!(allocator.0.used.get(), 0);
    }
}
