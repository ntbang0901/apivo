//! Memory allocation for QuickJS, with a separate limit per environment.
//!
//! QuickJS has its own limit, but when memory is so exhausted that it cannot create the error object it throws `null`,
//! indistinguishable from a user's `throw null`. Keeping the limit ourselves tells us that this happened.
//!
//! Each block has a header recording the size of the whole block, because QuickJS frees blocks without saying the size.
#![allow(unsafe_code)] // `Allocator` is an unsafe trait. All unsafe memory code of the crate is here.

use std::{
    alloc::{self, Layout},
    cell::Cell,
    ptr,
    rc::Rc,
};

use rquickjs::allocator::Allocator;

/// When a block larger than this is refused, QuickJS still has room to report the error normally.
const SMALL: usize = 64 * 1024;

/// How far the limit may be exceeded once reached, for small blocks only. Many places in QuickJS dereference a null pointer
/// or abort when a small allocation is refused, so scripts are stopped by the interrupt handler instead of a null pointer.
const RESERVE: usize = 128 * 1024 * 1024;

/// Extra memory for gathering results, so a script that used up its share can still report the error.
const FINISH_MEMORY: usize = 64 * 1024 * 1024;

/// Reading a JSON response into an object takes about this many times its bytes.
const ROOM_PER_BODY_BYTE: usize = 24;

/// Below this, the garbage of earlier scripts is not worth collecting early.
const MIN_GARBAGE: usize = 32 * 1024 * 1024;

/// From this size on, ask the operating system directly and give it back as soon as done. macOS `malloc` keeps large freed
/// blocks and rarely reuses them, so running scripts that read responses of a few MB one after another swells the process
/// to hundreds of MB, sometimes a few GB.
const LARGE: usize = 256 * 1024;

/// The operating system hands out memory by pages; 16 KB is the Apple silicon page and divisible by the 4 KB page elsewhere.
const PAGE: usize = 16 * 1024;

/// As long as the alignment, so what is given to QuickJS stays aligned.
const HEADER: usize = 16;

pub(crate) struct Budget {
    used: Cell<usize>,
    /// The configured limit.
    base: usize,
    limit: Cell<usize>,
    /// Still in use after the last garbage collection.
    kept: Cell<usize>,
    state: Cell<State>,
}

/// The share of the running script.
#[derive(Clone, Copy, Default)]
pub(crate) struct State {
    is_exhausted: bool,
    /// A large block was refused.
    is_refused: bool,
    /// Used when the script started.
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

    /// Starts a script. Returns the state of the script underneath, to give back to [`Self::leave`].
    pub(crate) fn enter(&self) -> State {
        self.state.replace(State {
            before: self.used.get(),
            ..State::default()
        })
    }

    pub(crate) fn leave(&self, below: State) {
        self.state.set(below);
    }

    /// Over the limit.
    pub(crate) fn is_exhausted(&self) -> bool {
        self.state.get().is_exhausted
    }

    /// The script has to be interrupted now.
    pub(crate) fn must_stop(&self) -> bool {
        self.state.get().must_stop
    }

    /// The script has stopped and only gathers results.
    pub(crate) fn finish(&self) {
        self.state.set(State {
            must_stop: false,
            is_finishing: true,
            ..self.state.get()
        });
    }

    /// The larger the response, the more room the script needs to read it. Not reduced again, because the script may have
    /// stored what it read in a global for later scripts.
    pub(crate) fn make_room(&self, body_bytes: usize) {
        let room = body_bytes.saturating_mul(ROOM_PER_BODY_BYTE);
        let limit = self.base.saturating_add(room);
        self.limit.set(self.limit.get().max(limit));
    }

    /// The error message when out of memory.
    pub(crate) fn problem(&self) -> String {
        let limit = self.limit.get();
        let is_shared = self.state.get().before > limit / 4;
        let whose = if is_shared {
            ", globals left by earlier scripts included"
        } else {
            ""
        };
        format!(
            "the script went over the memory limit ({} MB){whose}",
            limit / (1024 * 1024)
        )
    }

    pub(crate) fn is_refused(&self) -> bool {
        self.state.get().is_refused
    }

    /// So little is free that the next script would likely fail although it uses nothing much.
    pub(crate) fn is_crowded(&self) -> bool {
        self.used.get() > self.limit.get() / 2
    }

    /// Much of the memory in use may be garbage of finished scripts.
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
        // SAFETY: `layout` always has at least the header, so the size is not 0 and the write is inside the new block.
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

/// The size of a whole block that fits `size` bytes, header included.
fn plan(size: usize) -> Option<(usize, Layout)> {
    let total = size.checked_add(HEADER)?;
    let step = if total >= LARGE { PAGE } else { HEADER };
    let total = total.checked_next_multiple_of(step)?;
    Some((total, Layout::from_size_align(total, HEADER).ok()?))
}

/// Writes the size into the header and returns the part handed to QuickJS.
///
/// # Safety
/// `start` is null or the start of a block of `total` bytes, and `total` is not smaller than `HEADER`.
unsafe fn label(start: *mut u8, total: usize) -> *mut u8 {
    if start.is_null() {
        return start;
    }
    // SAFETY: see the function's conditions.
    unsafe {
        start.cast::<usize>().write(total);
        start.add(HEADER)
    }
}

/// The start of the block and the size of the whole block.
///
/// # Safety
/// `at` is a non-null value returned by `label` and not yet freed.
unsafe fn region(at: *mut u8) -> (*mut u8, usize) {
    // SAFETY: see the function's conditions.
    unsafe {
        let start = at.sub(HEADER);
        (start, start.cast::<usize>().read())
    }
}

// SAFETY: every block goes through `label`, is at least the requested size and 16 byte aligned.
unsafe impl Allocator for LimitedAllocator {
    fn alloc(&mut self, size: usize) -> *mut u8 {
        self.obtain(size, false)
    }

    fn calloc(&mut self, count: usize, size: usize) -> *mut u8 {
        self.obtain(count.saturating_mul(size), true)
    }

    unsafe fn dealloc(&mut self, at: *mut u8) {
        // SAFETY: QuickJS only frees blocks it received from here. `layout` is the same as at allocation.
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
        // SAFETY: as `dealloc`. When reallocation fails the old block stays, so the count stays too.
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
        // SAFETY: as `dealloc`.
        unsafe { region(at).1 - HEADER }
    }
}

#[cfg(unix)]
mod system {
    use std::ptr;

    /// New memory, all zeros; null when none is left.
    pub(super) fn take(size: usize) -> *mut u8 {
        // SAFETY: the new block is placed by the operating system and overlaps no other.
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
    /// `at` and `size` are of a block `take` handed out, not yet returned, and no longer used by anyone.
    pub(super) unsafe fn give_back(at: *mut u8, size: usize) {
        // SAFETY: see the function's conditions. It only fails on wrong arguments, so there is nothing to handle.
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

    /// Right on both sides of the boundary between small and large blocks.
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
            // SAFETY: `at` is a live block, and only the `size` bytes just requested are read and written.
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
        // SAFETY: returns a live block, once.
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
        assert!(
            !allocator.0.is_exhausted(),
            "the next script starts counting anew"
        );
        allocator.0.leave(below);
        allocator.0.finish();
        assert!(allocator.0.is_exhausted() && !allocator.0.must_stop());
        // SAFETY: returns the block just received, once.
        unsafe { allocator.dealloc(at) };
        assert_eq!(allocator.0.used.get(), 0);
    }
}
