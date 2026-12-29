use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};

use crate::{ApiError, space::lock};

type Slot<T> = Arc<Mutex<Option<Arc<T>>>>;

/// Recently computed things, so scrolling or switching tabs does not recompute.
pub(crate) struct Cache<K, T>(Mutex<VecDeque<(K, Slot<T>)>>);

impl<K, T> Default for Cache<K, T> {
    fn default() -> Self {
        Self(Mutex::default())
    }
}

/// Total text size kept. The thing just used is always kept, even over the limit alone. Everything
/// here can be recomputed from the response, so it is not kept generously.
const BUDGET: usize = 96 * 1024 * 1024;
const MOST: usize = 64;

impl<K: PartialEq, T> Cache<K, T> {
    /// When several places ask for one thing it is computed once.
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
        // An entry still computing has nothing to weigh, and must not be waited on.
        let weight = |(_, slot): &(K, Slot<T>)| {
            slot.try_lock()
                .map_or(0, |value| value.as_deref().map_or(0, weigh))
        };
        // Weigh once: an entry still computing can finish meanwhile, and weighing again would
        // subtract what was never added.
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
