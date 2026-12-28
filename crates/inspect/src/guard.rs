//! Runs the user's expression without letting it run forever. Rust cannot stop a thread from outside,
//! so the running work itself has to call [`tick`] often enough.

use std::{
    cell::Cell,
    panic::{self, AssertUnwindSafe},
    thread,
    time::{Duration, Instant},
};

/// Deep recursion in jq uses a lot of stack. The system only commits what is really used.
const STACK: usize = 256 * 1024 * 1024;
/// Stop with this much left, because a stack overflow takes the whole app down.
const RESERVE: usize = 32 * 1024 * 1024;

/// Why it was stopped midway.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stopped {
    TooLong,
    TooDeep,
    TooBig,
    /// A failure inside the library running the expression.
    Broken,
}

#[derive(Clone, Copy)]
struct Limits {
    deadline: Instant,
    stack: usize,
}

thread_local! {
    static LIMITS: Cell<Option<Limits>> = const { Cell::new(None) };
    static COUNT: Cell<u32> = const { Cell::new(0) };
    static MADE: Cell<usize> = const { Cell::new(0) };
}

fn here() -> usize {
    let marker = 0u8;
    std::ptr::from_ref(&marker) as usize
}

pub(crate) fn within<T: Send>(
    limit: Duration,
    work: impl FnOnce() -> T + Send,
) -> Result<T, Stopped> {
    let guarded = move || {
        LIMITS.set(Some(Limits {
            deadline: Instant::now() + limit,
            stack: here(),
        }));
        panic::catch_unwind(AssertUnwindSafe(work)).map_err(|why| {
            *why.downcast::<Stopped>()
                .unwrap_or(Box::new(Stopped::Broken))
        })
    };
    thread::scope(|scope| {
        let started = thread::Builder::new()
            .stack_size(STACK)
            .spawn_scoped(scope, guarded);
        match started.map(|running| running.join()) {
            Ok(Ok(result)) => result,
            _ => Err(Stopped::Broken),
        }
    })
}

/// Breaks out of the running work. Unlike `panic!`, nothing is printed.
pub(crate) fn stop(why: Stopped) -> ! {
    panic::resume_unwind(Box::new(why))
}

/// Another value was produced. An endless list fills memory before the time runs out.
pub(crate) fn made(most: usize) {
    let made = MADE.get() + 1;
    MADE.set(made);
    if made > most {
        stop(Stopped::TooBig);
    }
    tick();
}

pub(crate) fn tick() {
    let Some(Limits { deadline, stack }) = LIMITS.get() else {
        return;
    };
    if stack.abs_diff(here()) > STACK - RESERVE {
        stop(Stopped::TooDeep);
    }
    let count = COUNT.get().wrapping_add(1);
    COUNT.set(count);
    // Reading the clock costs more than anything else here.
    if count.is_multiple_of(256) && Instant::now() > deadline {
        stop(Stopped::TooLong);
    }
}
