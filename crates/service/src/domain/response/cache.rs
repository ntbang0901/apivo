use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};

use crate::{ApiError, space::lock};

type Slot<T> = Arc<Mutex<Option<Arc<T>>>>;

/// Những thứ vừa tính ra, để cuộn hay đổi tab không phải tính lại.
pub(crate) struct Cache<K, T>(Mutex<VecDeque<(K, Slot<T>)>>);

impl<K, T> Default for Cache<K, T> {
    fn default() -> Self {
        Self(Mutex::default())
    }
}

/// Tổng dung lượng chữ được giữ. Thứ vừa dùng luôn được giữ, dù một mình nó đã vượt mức. Mọi thứ ở đây
/// tính lại được từ response, nên không giữ rộng tay.
const BUDGET: usize = 96 * 1024 * 1024;
const MOST: usize = 64;

impl<K: PartialEq, T> Cache<K, T> {
    /// Nhiều nơi cùng xin một thứ thì chỉ tính một lần.
    pub fn get(
        &self,
        key: K,
        weigh: fn(&T) -> usize,
        make: impl FnOnce() -> Result<T, ApiError>,
    ) -> Result<Arc<T>, ApiError> {
        let slot = {
            let mut entries = lock(&self.0);
            let known = entries.iter().position(|(other, _)| *other == key);
            let entry = known
                .and_then(|place| entries.remove(place))
                .unwrap_or_else(|| (key, Slot::default()));
            let slot = entry.1.clone();
            entries.push_back(entry);
            slot
        };
        let mut place = lock(&slot);
        if let Some(value) = &*place {
            return Ok(value.clone());
        }
        let value = Arc::new(make()?);
        *place = Some(value.clone());
        drop(place);
        self.trim(weigh);
        Ok(value)
    }

    fn trim(&self, weigh: fn(&T) -> usize) {
        let mut entries = lock(&self.0);
        // Chỗ đang tính dở thì chưa có gì để cân, và cũng không được chờ nó.
        let weight = |(_, slot): &(K, Slot<T>)| {
            slot.try_lock()
                .map_or(0, |value| value.as_deref().map_or(0, weigh))
        };
        // Cân một lần: chỗ đang tính dở có thể xong giữa chừng, cân lại là trừ đi thứ chưa từng cộng.
        let weights: Vec<usize> = entries.iter().map(weight).collect();
        let mut total: usize = weights.iter().sum();
        for weight in weights {
            if entries.len() <= MOST && (total <= BUDGET || entries.len() <= 1) {
                break;
            }
            entries.pop_front();
            total -= weight;
        }
    }
}
