//! One JSON object per line, written as each request finishes so other programs can follow along.

use std::{
    io::{self, Write},
    sync::{Mutex, MutexGuard, PoisonError},
};

use s1post_runner::{Event, Listener};
use serde_json::{Value, json};

use super::{RunRecord, record};
use crate::{ledger::Gather, masks::Masks};

pub struct Lines {
    masks: Masks,
    state: Mutex<State>,
}

struct State {
    out: Box<dyn Write + Send>,
    gather: Gather,
    /// The first write error. It cannot be reported right away, in the middle of a run.
    problem: Option<io::Error>,
}

impl State {
    fn write(&mut self, kind: &str, mut line: Value) {
        line["type"] = kind.into();
        let written = writeln!(self.out, "{line}").and_then(|()| self.out.flush());
        if let (Err(error), None) = (written, &self.problem) {
            self.problem = Some(error);
        }
    }
}

impl Lines {
    pub fn new(out: Box<dyn Write + Send>, masks: Masks) -> Self {
        let state = State {
            out,
            gather: Gather::default(),
            problem: None,
        };
        Self {
            masks,
            state: Mutex::new(state),
        }
    }

    pub fn end(&self, run: &RunRecord) {
        self.lock().write("end", record::run(run, &self.masks));
    }

    pub fn problem(&self) -> Option<io::Error> {
        self.lock().problem.take()
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Listener for Lines {
    fn on(&self, event: &Event) {
        let mut state = self.lock();
        match event {
            Event::RunStarted {
                collection,
                iterations,
                requests,
            } => {
                let name = self.masks.text(collection);
                let line = json!({"name": name, "iterations": iterations, "requests": requests});
                state.write("run", line);
            }
            Event::Warning { item: None, text } => {
                state.write("warning", json!({"text": self.masks.text(text)}));
            }
            event => {
                if let Some(record) = state.gather.on(event) {
                    state.write("request", record::item(&record, &self.masks, None));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use s1post_runner::Redactor;

    use super::*;
    use crate::sample::{self, Shared};

    #[test]
    fn every_request_gets_a_line_as_soon_as_it_ends() {
        let shared = Shared::default();
        let masks = Masks::new(Redactor::new());
        masks.learn(&sample::scopes());
        let lines = Lines::new(Box::new(shared.clone()), masks);
        let read = || -> Vec<Value> {
            let text = shared.text();
            text.lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect()
        };
        let mut events = sample::events();
        events.insert(
            1,
            Event::Warning {
                item: None,
                text: "duplicate name".to_owned(),
            },
        );
        let mut seen = vec![];
        for event in &events {
            lines.on(event);
            seen.push(read().len());
        }
        assert_eq!(seen[..10], [1, 2, 2, 2, 2, 2, 2, 2, 3, 3]);
        lines.end(&sample::run_record());

        let all = read();
        let kinds: Vec<_> = all
            .iter()
            .map(|line| line["type"].as_str().unwrap())
            .collect();
        assert_eq!(
            kinds,
            [
                "run", "warning", "request", "request", "request", "request", "end"
            ]
        );
        assert_eq!(
            all[0],
            json!({"type": "run", "name": "Shop", "iterations": 1, "requests": 4})
        );
        assert_eq!(all[1]["text"], "duplicate name");
        assert_eq!(all[2]["console"][0]["text"], "token is {\"t\":\"****\"} 1");
        assert_eq!(all[3]["traffic"].as_array().unwrap().len(), 2);
        assert_eq!(all[6]["end"], "completed");
        assert_eq!(all[6]["failures"], 3);
        assert!(!shared.text().contains(sample::SECRET));
        assert!(lines.problem().is_none());
    }

    struct Full;

    impl Write for Full {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::ErrorKind::StorageFull.into())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_write_error_is_kept_for_the_end() {
        let lines = Lines::new(Box::new(Full), Masks::new(Redactor::new()));
        sample::events().iter().for_each(|event| lines.on(event));
        assert_eq!(lines.problem().unwrap().kind(), io::ErrorKind::StorageFull);
    }
}
