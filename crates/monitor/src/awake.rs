//! Stops the machine from idle sleeping while a monitor runs. Does nothing outside macOS.

use std::sync::mpsc::{Sender, channel};

/// In effect for as long as this value is held.
#[derive(Debug)]
pub struct Awake(
    #[allow(dead_code, reason = "dropping it tells the other thread")] Option<Sender<()>>,
);

/// A run is in progress: the machine must not idle sleep.
pub fn keep_awake() -> Awake {
    keep(false)
}

/// Nothing is due: only keeps macOS from throttling a hidden app's timers. The machine may sleep.
pub fn keep_responsive() -> Awake {
    keep(true)
}

#[cfg(target_os = "macos")]
fn keep(lets_sleep: bool) -> Awake {
    use objc2::{rc::Retained, runtime::ProtocolObject};
    use objc2_foundation::{NSActivityOptions, NSObjectProtocol, NSProcessInfo, NSString};

    /// Must be the object `beginActivity` returned, and be ended exactly once.
    #[allow(
        unsafe_code,
        reason = "endActivity only requires the object returned by beginActivity"
    )]
    fn end(info: &NSProcessInfo, activity: &ProtocolObject<dyn NSObjectProtocol>) {
        // SAFETY: `activity` was created by this same `info` and has not been ended.
        unsafe { info.endActivity(activity) }
    }

    let (keep, released) = channel::<()>();
    // The macOS object cannot move between threads, so a dedicated thread owns it.
    let holder = std::thread::Builder::new().name("keep-awake".into());
    let started = holder.spawn(move || {
        let options = match lets_sleep {
            true => NSActivityOptions::UserInitiatedAllowingIdleSystemSleep,
            false => NSActivityOptions::UserInitiated,
        };
        let info = NSProcessInfo::processInfo();
        let reason = NSString::from_str("s1post is watching a monitor");
        let activity: Retained<_> = info.beginActivityWithOptions_reason(options, &reason);
        // An error means the other end has been dropped.
        let _ = released.recv();
        end(&info, &activity);
    });
    Awake(started.ok().map(|_| keep))
}

#[cfg(not(target_os = "macos"))]
fn keep(_: bool) -> Awake {
    let _ = channel::<()>;
    Awake(None)
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use std::{process::Command, thread::sleep, time::Duration};

    use super::*;

    fn held() -> bool {
        let listed = Command::new("/usr/bin/pmset")
            .args(["-g", "assertions"])
            .output()
            .unwrap();
        let mine = format!("pid {}(", std::process::id());
        let listed = String::from_utf8_lossy(&listed.stdout).into_owned();
        listed
            .lines()
            .any(|line| line.contains(&mine) && line.contains("PreventUserIdleSystemSleep"))
    }

    fn becomes(expected: bool) -> bool {
        (0..100).any(|_| {
            sleep(Duration::from_millis(20));
            held() == expected
        })
    }

    #[test]
    fn the_machine_is_kept_awake_only_while_held() {
        let awake = keep_awake();
        assert!(becomes(true));
        drop(awake);
        assert!(becomes(false));
    }
}
