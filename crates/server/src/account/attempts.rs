//! Chậm dần khi có người dò mật khẩu.

use std::{
    collections::HashMap,
    net::IpAddr,
    sync::{Mutex, PoisonError},
};

const ACCOUNT_TRIES: u32 = 5;
const ADDRESS_TRIES: u32 = 20;
const LONGEST_WAIT: i64 = 60_000;
/// Lâu không thử gì thì quên số lần sai.
const FORGET: i64 = 15 * 60 * 1000;
const KEPT: usize = 10_000;

#[derive(Clone, PartialEq, Eq, Hash)]
enum Who {
    Login(String),
    Address(IpAddr),
}

/// Số lần sai liền, chỉ giữ trong bộ nhớ. Không khóa hẳn tài khoản: khóa hẳn là cách để người lạ khóa
/// chủ nhà.
#[derive(Default)]
pub struct Attempts(Mutex<HashMap<Who, (u32, i64)>>);

impl Attempts {
    /// Ghi trước là sai, để nhiều lượt cùng lúc không lọt; đúng thì [`Attempts::succeeded`] gỡ ra.
    /// Phải chờ thì trả số giây.
    pub fn start(&self, login: &str, ip: IpAddr, now: i64) -> Result<(), u64> {
        let keys = [
            (Who::Login(login.into()), ACCOUNT_TRIES),
            (Who::Address(ip), ADDRESS_TRIES),
        ];
        let mut tries = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if tries.len() >= KEPT {
            tries.retain(|_, (_, last)| now - *last < FORGET);
        }
        for (key, free) in &keys {
            let Some(&(failed, last)) = tries.get(key) else {
                continue;
            };
            if now - last >= FORGET {
                tries.remove(key);
            } else if failed >= *free {
                let wait = (1000i64 << (failed - free).min(6)).min(LONGEST_WAIT);
                if now < last + wait {
                    return Err(((last + wait - now) as u64).div_ceil(1000));
                }
            }
        }
        for (key, _) in keys {
            let entry = tries.entry(key).or_default();
            *entry = (entry.0 + 1, now);
        }
        Ok(())
    }

    /// Thời gian chờ tính từ lúc biết là sai, không phải từ lúc bắt đầu thử: băm mật khẩu khi máy bận
    /// có thể lâu hơn cả khoảng chờ.
    pub fn failed(&self, login: &str, ip: IpAddr, now: i64) {
        let mut tries = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        for key in [Who::Login(login.into()), Who::Address(ip)] {
            if let Some(entry) = tries.get_mut(&key) {
                entry.1 = entry.1.max(now);
            }
        }
    }

    pub fn succeeded(&self, login: &str, ip: IpAddr) {
        let mut tries = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        tries.remove(&Who::Login(login.into()));
        if let Some(entry) = tries.get_mut(&Who::Address(ip)) {
            entry.0 = entry.0.saturating_sub(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_wrong_tries_in_a_row_start_a_growing_wait() {
        let attempts = Attempts::default();
        let ip = IpAddr::from([10, 0, 0, 1]);
        for _ in 0..5 {
            attempts.start("linh", ip, -3000).unwrap();
        }
        attempts.failed("linh", ip, 0);
        assert_eq!(attempts.start("linh", ip, 0), Err(1));
        attempts.start("linh", ip, 1000).unwrap();
        assert_eq!(attempts.start("linh", ip, 1000), Err(2));
        attempts.start("an", ip, 1000).unwrap();
        attempts.succeeded("linh", ip);
        attempts.start("linh", ip, 1000).unwrap();
    }

    #[test]
    fn one_address_trying_many_names_is_slowed_too_and_forgiven_later() {
        let attempts = Attempts::default();
        let ip = IpAddr::from([10, 0, 0, 1]);
        for n in 0..20 {
            attempts.start(&format!("u{n}"), ip, 0).unwrap();
        }
        assert!(attempts.start("một người mới", ip, 0).is_err());
        attempts
            .start("một người mới", IpAddr::from([10, 0, 0, 2]), 0)
            .unwrap();
        attempts.start("một người mới", ip, FORGET).unwrap();
    }
}
