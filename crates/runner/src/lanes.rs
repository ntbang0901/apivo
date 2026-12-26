//! Nhiều phần của một lần chạy cùng chạy một lúc.

use std::{
    ops::Range,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
};

use s1post_core::{Scope, Scopes, Variable};
use tokio::task::JoinSet;

use crate::{
    event::Event,
    item::Finished,
    run::{Course, Run, RunEnd, attempt_until_good},
    session::Session,
};

/// Biến của vòng đứng sau cùng trong những vòng đã xong.
pub(crate) struct Last(Arc<Mutex<(Option<usize>, Scopes)>>);

impl Last {
    pub fn new(start: Scopes) -> Self {
        Self(Arc::new(Mutex::new((None, start))))
    }

    fn keep(&self, lap: usize, scopes: Scopes) {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if kept.0 < Some(lap) {
            *kept = (Some(lap), scopes);
        }
    }

    pub fn scopes(self) -> Scopes {
        let kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        kept.1.clone()
    }
}

/// Mỗi luồng nhận vòng kế tiếp chưa ai chạy. Vòng nào cũng bắt đầu từ `start`, nên kết quả không tùy
/// vào việc luồng nào nhanh hơn.
pub(crate) async fn drive(
    session: &Arc<Session>,
    course: &Arc<Course>,
    start: &Scopes,
    last: &Last,
) -> RunEnd {
    let next = Arc::new(AtomicUsize::new(0));
    let mut workers = JoinSet::new();
    for _ in 0..course.threads.min(course.laps.len()) {
        let tools = if course.shared_cookies {
            session.tools.clone()
        } else {
            Arc::new(session.tools.with_own_jar())
        };
        let (session, course, start) = (session.clone(), course.clone(), start.clone());
        let (next, last) = (next.clone(), Last(last.0.clone()));
        workers.spawn(async move {
            loop {
                let lap = next.fetch_add(1, Ordering::Relaxed);
                let is_over = lap >= course.laps.len() || course.stopped.load(Ordering::Relaxed);
                if is_over {
                    return;
                }
                let own = session.fork(&tools, course.laps.at(lap).0, None);
                let mut run = Run::new(own, course.clone(), start.clone());
                run.lap(lap).await;
                last.keep(lap, run.scopes);
            }
        });
    }
    while workers.join_next().await.is_some() {}
    if course.stopped.load(Ordering::Relaxed) {
        RunEnd::StoppedOnFailure
    } else {
        RunEnd::Completed
    }
}

/// Chạy cùng lúc những request mà người dùng nói là không phụ thuộc nhau. Trả về biến sau khi gộp thay
/// đổi của chúng theo thứ tự trong vòng, hoặc `None` khi có chỗ hỏng và phải dừng.
pub(crate) async fn together(run: &Run, places: Range<usize>, iteration: u32) -> Option<Scopes> {
    let mut working = JoinSet::new();
    for position in places {
        let session = run
            .session
            .fork(&run.session.tools, iteration, Some(position));
        let (course, scopes) = (run.course.clone(), run.scopes.clone());
        let place = run.place(position, iteration);
        working.spawn(async move {
            let Finished {
                mut report,
                next,
                scopes,
            } = attempt_until_good(&session, &course, place, scopes, |_| {}).await;
            if next.is_some() {
                let text =
                    "setNextRequest không có tác dụng khi request chạy cùng lúc với request khác";
                session.warn(&report.item, text.to_owned());
            }
            let stops = session.should_stop(&report);
            report.warnings = session.take_warnings();
            session.emit(Event::ItemFinished(Arc::new(report)));
            (position, scopes, stops)
        });
    }
    let mut done = vec![];
    while let Some(finished) = working.join_next().await {
        done.extend(finished.ok());
    }
    if done.iter().any(|(_, _, stops)| *stops) {
        return None;
    }
    done.sort_by_key(|(position, ..)| *position);
    let mut merged = run.scopes.clone();
    for (_, after, _) in done {
        let before = &run.scopes;
        take_changes(
            &mut merged.environment,
            &before.environment,
            after.environment,
        );
        take_changes(&mut merged.globals, &before.globals, after.globals);
        take_changes(&mut merged.collection, &before.collection, after.collection);
        take_changes(&mut merged.local, &before.local, after.local);
    }
    Some(merged)
}

fn take_changes(merged: &mut Scope, before: &Scope, after: Scope) {
    let is_gone = |old: &Variable| !after.values.iter().any(|new| new.key == old.key);
    let gone: Vec<&str> = before
        .values
        .iter()
        .filter(|old| is_gone(old))
        .map(|old| old.key.as_str())
        .collect();
    merged
        .values
        .retain(|variable| !gone.contains(&variable.key.as_str()));
    for new in after.values {
        if !before.values.contains(&new) {
            merged.set(new.key, new.value);
        }
    }
}
