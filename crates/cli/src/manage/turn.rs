//! Hai lệnh cùng sửa một workspace thì lệnh sau đợi lệnh trước, vì cả hai đều đọc rồi mới ghi. Coding
//! agent và script hay gọi nhiều lệnh một lúc.

use std::{
    env,
    fs::{File, OpenOptions, TryLockError},
    hash::{DefaultHasher, Hash, Hasher},
    path::Path,
    thread::sleep,
    time::{Duration, Instant},
};

use s1post_shared::workspace::real;

const STEP: Duration = Duration::from_millis(20);
/// Đợi lâu hơn chừng này thì nói cho người dùng biết đang đợi gì.
const QUIET: Duration = Duration::from_secs(2);

/// Lượt sửa, hết khi biến này mất.
pub struct Turn(#[expect(dead_code, reason = "giữ khóa tới khi bị bỏ")] File);

/// `None` khi máy không cho khóa file: lệnh vẫn chạy, chỉ không có ai xếp hàng.
pub fn wait(root: &Path) -> Option<Turn> {
    let mut hasher = DefaultHasher::new();
    real(root).hash(&mut hasher);
    // Nằm ngoài workspace để không lọt vào git.
    let path = env::temp_dir().join(format!("s1post-{:016x}.lock", hasher.finish()));
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(false);
    let file = options.open(path).ok()?;
    let start = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Some(Turn(file)),
            Err(TryLockError::Error(_)) => return None,
            Err(TryLockError::WouldBlock) if start.elapsed() < QUIET => sleep(STEP),
            Err(TryLockError::WouldBlock) => break,
        }
    }
    crate::note("Đang đợi một lệnh khác sửa xong workspace này");
    file.lock().ok()?;
    Some(Turn(file))
}
