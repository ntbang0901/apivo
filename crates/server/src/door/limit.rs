//! Giới hạn lượt gọi: mỗi khóa một xô, người chưa có khóa thì tính theo địa chỉ.

use std::{
    collections::HashMap,
    net::IpAddr,
    sync::{Mutex, PoisonError},
};

/// Số lượt một giây và số lượt dồn được.
#[derive(Clone, Copy, Debug)]
pub struct Pace {
    pub per_second: f64,
    pub burst: f64,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Bucket {
    Key(String),
    Address(IpAddr),
}

const KEPT: usize = 10_000;

pub struct Rates {
    key: Pace,
    address: Pace,
    /// Số lượt còn lại, và mốc tính lần cuối theo mili giây.
    buckets: Mutex<HashMap<Bucket, (f64, i64)>>,
}

impl Default for Rates {
    fn default() -> Self {
        Self::new(
            Pace {
                per_second: 20.0,
                burst: 100.0,
            },
            Pace {
                per_second: 5.0,
                burst: 30.0,
            },
        )
    }
}

impl Rates {
    pub fn new(key: Pace, address: Pace) -> Self {
        Self {
            key,
            address,
            buckets: Mutex::default(),
        }
    }

    /// Lấy một lượt. Hết thì trả số giây nên chờ.
    pub fn take(&self, bucket: Bucket, now: i64) -> Result<(), u64> {
        let pace = match bucket {
            Bucket::Key(_) => self.key,
            Bucket::Address(_) => self.address,
        };
        let mut buckets = self.buckets.lock().unwrap_or_else(PoisonError::into_inner);
        if buckets.len() >= KEPT {
            // Xô đã đầy lại thì bỏ đi cũng như giữ.
            let fastest = self.key.per_second.min(self.address.per_second);
            let refill = (self.key.burst.max(self.address.burst) / fastest * 1000.0) as i64;
            buckets.retain(|_, (_, at)| now - *at < refill);
        }
        let (left, at) = buckets.entry(bucket).or_insert((pace.burst, now));
        let passed = (now - *at).max(0) as f64 / 1000.0;
        *left = (*left + passed * pace.per_second).min(pace.burst);
        *at = now;
        if *left < 1.0 {
            return Err(((1.0 - *left) / pace.per_second).ceil() as u64);
        }
        *left -= 1.0;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_burst_is_allowed_then_one_call_at_a_time() {
        let rates = Rates::default();
        let key = || Bucket::Key("k".into());
        for _ in 0..100 {
            rates.take(key(), 0).unwrap();
        }
        assert_eq!(rates.take(key(), 0), Err(1));
        rates.take(key(), 50).unwrap();
        assert!(rates.take(key(), 50).is_err());
        rates.take(Bucket::Key("khác".into()), 50).unwrap();
    }
}
