//! Giữ máy không ngủ vì rảnh trong lúc một monitor đang chạy. Hệ khác macOS thì không làm gì.

use std::sync::mpsc::{Sender, channel};

/// Còn giữ giá trị này thì còn hiệu lực.
#[derive(Debug)]
pub struct Awake(#[allow(dead_code, reason = "thả ra là luồng kia biết")] Option<Sender<()>>);

/// Đang chạy: máy không được ngủ vì rảnh.
pub fn keep_awake() -> Awake {
    keep(false)
}

/// Chưa tới giờ: chỉ để macOS không bóp hẹn giờ của app đang ẩn, máy vẫn ngủ được.
pub fn keep_responsive() -> Awake {
    keep(true)
}

#[cfg(target_os = "macos")]
fn keep(lets_sleep: bool) -> Awake {
    use objc2::{rc::Retained, runtime::ProtocolObject};
    use objc2_foundation::{NSActivityOptions, NSObjectProtocol, NSProcessInfo, NSString};

    /// Phải đúng là đối tượng mà `beginActivity` trả về, và chỉ kết thúc một lần.
    #[allow(
        unsafe_code,
        reason = "endActivity chỉ đòi đúng đối tượng của beginActivity"
    )]
    fn end(info: &NSProcessInfo, activity: &ProtocolObject<dyn NSObjectProtocol>) {
        // SAFETY: `activity` do chính `info` này tạo ra và chưa được kết thúc.
        unsafe { info.endActivity(activity) }
    }

    let (keep, released) = channel::<()>();
    // Đối tượng của macOS không chuyển luồng được, nên một luồng riêng giữ nó.
    let holder = std::thread::Builder::new().name("giu-may-thuc".into());
    let started = holder.spawn(move || {
        let options = match lets_sleep {
            true => NSActivityOptions::UserInitiatedAllowingIdleSystemSleep,
            false => NSActivityOptions::UserInitiated,
        };
        let info = NSProcessInfo::processInfo();
        let reason = NSString::from_str("s1post đang trông monitor");
        let activity: Retained<_> = info.beginActivityWithOptions_reason(options, &reason);
        // Lỗi nghĩa là đầu kia đã được thả.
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
