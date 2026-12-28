use std::{
    collections::BTreeMap,
    iter::Peekable,
    sync::{Arc, Mutex, PoisonError},
};

use crate::event::{Event, Lane, Listener, Reveal};

/// Delivers events to the listener in iteration order even when iterations run at once.
///
/// Listeners written for sequential runs then work unchanged. The first unfinished iteration is
/// delivered live, later ones wait their turn.
pub struct Ordered {
    inner: Arc<dyn Listener>,
    waiting: Mutex<Waiting>,
}

struct Waiting {
    /// Iterations in delivery order. The first one is being delivered live.
    laps: Peekable<Box<dyn Iterator<Item = u32> + Send>>,
    kept: BTreeMap<u32, Lap>,
}

#[derive(Default)]
struct Lap {
    ready: Vec<Event>,
    /// Events of requests running at once, by position in the iteration.
    beside: BTreeMap<usize, Vec<Event>>,
    is_over: bool,
}

impl Lap {
    fn join(&mut self) {
        let beside = std::mem::take(&mut self.beside);
        self.ready.extend(beside.into_values().flatten());
    }
}

impl Ordered {
    /// `laps` are the iterations that will run.
    pub fn new(
        inner: Arc<dyn Listener>,
        laps: impl IntoIterator<Item = u32, IntoIter: Send + 'static>,
    ) -> Self {
        let laps: Box<dyn Iterator<Item = u32> + Send> = Box::new(laps.into_iter());
        Self {
            inner,
            waiting: Mutex::new(Waiting {
                laps: laps.peekable(),
                kept: BTreeMap::new(),
            }),
        }
    }

    /// Delivers what is still waiting when the run stopped midway.
    pub fn finish(&self) {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        for (_, mut lap) in std::mem::take(&mut waiting.kept) {
            lap.join();
            lap.ready.iter().for_each(|event| self.inner.on(event));
        }
    }
}

impl Listener for Ordered {
    fn on(&self, event: &Event) {
        self.inner.on(event);
    }

    fn reveal(&self, found: Reveal<'_>) {
        self.inner.reveal(found);
    }

    fn on_lane(&self, lane: Lane, event: &Event) {
        if matches!(
            event,
            Event::RunStarted { .. } | Event::Warning { item: None, .. }
        ) {
            return self.inner.on(event);
        }
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        let own = waiting.kept.entry(lane.iteration).or_default();
        match lane.beside {
            Some(position) => own.beside.entry(position).or_default().push(event.clone()),
            None => {
                own.join();
                own.ready.push(event.clone());
                own.is_over = matches!(event, Event::IterationFinished { .. });
            }
        }
        while let Some(first) = waiting.laps.peek().copied() {
            let Some(lap) = waiting.kept.get_mut(&first) else {
                return;
            };
            lap.ready.drain(..).for_each(|event| self.inner.on(&event));
            if !lap.is_over {
                return;
            }
            waiting.kept.remove(&first);
            waiting.laps.next();
        }
    }
}
