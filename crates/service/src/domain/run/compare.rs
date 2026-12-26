//! So hai lần chạy cùng một thứ: cái gì mới hỏng, cái gì hết hỏng, cái gì chậm hẳn đi.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    past::{detail, each_row, opened},
    result::{OpenedRun, RowOutcome, RunEntry, RunItemInfo, RunRow, RunSetup, RunState},
};
use crate::{ApiError, ctx::Ctx};

/// Chậm hơn chừng này lần, và chừng này mili giây, mới đáng nói. Một mình tỉ lệ thì 2 ms thành 4 ms
/// cũng thành chuyện.
const RATIO: f64 = 1.5;
const GAP: f64 = 100.0;

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct CompareRuns {
    run: i64,
    /// Trống là lần gần nhất trước đó chạy cùng những thứ này.
    other: Option<i64>,
}

#[derive(Debug, Serialize, TS)]
pub(super) struct RunComparison {
    /// Lần chạy được đem ra so.
    other: RunEntry,
    /// Trước đạt, giờ hỏng. Là `seq` trong lần chạy này.
    broken: Vec<u32>,
    /// Trước hỏng, giờ đạt. Là `seq` trong lần chạy này.
    fixed: Vec<u32>,
    /// Chậm đi nhiều nhất đứng đầu.
    slower: Vec<SlowerItem>,
}

#[derive(Debug, PartialEq, Serialize, TS)]
pub(super) struct SlowerItem {
    /// Vị trí trong danh sách request của lần chạy này.
    item: u32,
    /// Trung bình, tính bằng mili giây.
    before: f64,
    now: f64,
}

/// `null` khi chưa có lần nào khác để so.
pub(super) async fn compare(
    ctx: Ctx,
    params: CompareRuns,
) -> Result<Option<RunComparison>, ApiError> {
    ctx.blocking(move |ctx| {
        let current = opened(ctx, params.run)?;
        let other = match params.other {
            Some(other) => Some(other),
            None => before(ctx, &current.entry)?,
        };
        let Some(other) = other else {
            return Ok(None);
        };
        let other = opened(ctx, other)?;
        let (old, new) = (Side::read(ctx, &other)?, Side::read(ctx, &current)?);
        Ok(Some(RunComparison {
            other: other.entry,
            broken: new.turned(&old, false),
            fixed: new.turned(&old, true),
            slower: new.slower(&old),
        }))
    })
    .await
}

/// Lần gần nhất trước đó ở cùng môi trường, không có thì ở môi trường khác. Lần chỉ chạy lại vài chỗ
/// không tính: những dòng nó không chạy sẽ không bao giờ hiện ra là mới hỏng.
fn before(ctx: &Ctx, current: &RunEntry) -> Result<Option<i64>, ApiError> {
    let mut elsewhere = None;
    let space = &ctx.space()?.id;
    // Lần chạy của monitor so với lần trước của chính monitor đó, không lẫn với lần chạy tay.
    let records = match &current.monitor {
        Some(monitor) => ctx.db().monitor_runs(space, monitor, u32::MAX)?,
        None => ctx.db().runs(space)?,
    };
    for record in records {
        let entry = RunEntry::read(record)?;
        let earlier = (entry.at, entry.id) < (current.at, current.id);
        let same = match current.targets.is_empty() {
            // File nhập vào không cho biết đã chạy những gì, chỉ còn cái tên.
            true => entry.name == current.name,
            false => entry.targets == current.targets,
        };
        let wanted = earlier && same && entry.state != RunState::Running;
        let is_here = entry.environment == current.environment;
        if !wanted || (!is_here && elsewhere.is_some()) {
            continue;
        }
        let setup: RunSetup = serde_json::from_value(detail(ctx, entry.id)?.config)?;
        if !setup.only.is_empty() {
            continue;
        }
        if is_here {
            return Ok(Some(entry.id));
        }
        elsewhere = Some(entry.id);
    }
    Ok(elsewhere)
}

/// Cùng một request qua các lần chạy.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Same {
    Id(String),
    Place(Vec<String>, String),
}

impl Same {
    fn of(info: &RunItemInfo) -> Self {
        match &info.id {
            Some(id) => Self::Id(id.clone()),
            None => Self::Place(info.path.clone(), info.name.clone()),
        }
    }
}

struct Side {
    items: Vec<Same>,
    rows: Vec<RunRow>,
}

impl Side {
    fn read(ctx: &Ctx, run: &OpenedRun) -> Result<Self, ApiError> {
        let mut rows = vec![];
        each_row(ctx, run.entry.id, |row| rows.push(row))?;
        Ok(Self {
            items: run.items.iter().map(Same::of).collect(),
            rows,
        })
    }

    fn outcomes(&self) -> HashMap<(&Same, u32), bool> {
        let judged = self.rows.iter().filter_map(|row| {
            let passed = match row.outcome {
                RowOutcome::Passed => true,
                RowOutcome::Failed | RowOutcome::Error => false,
                RowOutcome::Skipped => return None,
            };
            Some(((self.items.get(row.item as usize)?, row.iteration), passed))
        });
        judged.collect()
    }

    /// Những dòng đã đổi từ hỏng sang đạt, hoặc ngược lại khi `passed` là `false`.
    fn turned(&self, old: &Self, passed: bool) -> Vec<u32> {
        let (before, now) = (old.outcomes(), self.outcomes());
        let changed = |row: &&RunRow| {
            let Some(item) = self.items.get(row.item as usize) else {
                return false;
            };
            let key = (item, row.iteration);
            now.get(&key) == Some(&passed) && before.get(&key) == Some(&!passed)
        };
        let rows = self.rows.iter().filter(changed);
        rows.map(|row| row.seq).collect()
    }

    fn averages(&self) -> HashMap<&Same, f64> {
        let mut sums: HashMap<&Same, (f64, f64)> = HashMap::new();
        for row in self.rows.iter().filter(|row| row.status.is_some()) {
            if let Some(item) = self.items.get(row.item as usize) {
                let sum = sums.entry(item).or_default();
                *sum = (sum.0 + row.elapsed, sum.1 + 1.0);
            }
        }
        let average = |(item, (sum, count))| (item, sum / count);
        sums.into_iter().map(average).collect()
    }

    fn slower(&self, old: &Self) -> Vec<SlowerItem> {
        let (before, now) = (old.averages(), self.averages());
        let mut found: Vec<SlowerItem> = (0..)
            .zip(&self.items)
            .filter_map(|(item, same)| {
                let (before, now) = (*before.get(same)?, *now.get(same)?);
                let slower = now >= before * RATIO && now - before >= GAP;
                slower.then_some(SlowerItem { item, before, now })
            })
            .collect();
        found.sort_by(|a, b| (b.now - b.before).total_cmp(&(a.now - a.before)));
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn side(ids: &[&str], rows: &[(u32, u32, RowOutcome, f64)]) -> Side {
        let row = |(seq, (item, iteration, outcome, elapsed)): (u32, &(u32, u32, _, f64))| RunRow {
            seq,
            item: *item,
            iteration: *iteration,
            outcome: *outcome,
            elapsed: *elapsed,
            status: Some(200),
            ..RunRow::default()
        };
        Side {
            items: ids.iter().map(|id| Same::Id((*id).into())).collect(),
            rows: (0..).zip(rows).map(row).collect(),
        }
    }

    #[test]
    fn places_are_matched_by_request_and_round() {
        use RowOutcome::{Error, Failed, Passed, Skipped};
        let old = side(
            &["a", "b"],
            &[
                (0, 0, Passed, 1.0),
                (1, 0, Failed, 1.0),
                (0, 1, Error, 1.0),
                (1, 1, Skipped, 1.0),
            ],
        );
        let new = side(
            &["b", "c", "a"],
            &[
                (2, 0, Failed, 1.0),
                (0, 0, Passed, 1.0),
                (1, 0, Failed, 1.0),
                (2, 1, Passed, 1.0),
                (0, 1, Failed, 1.0),
            ],
        );
        assert_eq!(new.turned(&old, false), [0]);
        assert_eq!(new.turned(&old, true), [1, 3]);
    }

    #[test]
    fn a_small_wobble_is_not_slower() {
        use RowOutcome::Passed;
        let ids = ["a", "b", "c"];
        let old = side(
            &ids,
            &[
                (0, 0, Passed, 2.0),
                (1, 0, Passed, 1000.0),
                (2, 0, Passed, 100.0),
            ],
        );
        let new = side(
            &ids,
            &[
                (0, 0, Passed, 50.0),
                (1, 0, Passed, 1300.0),
                (2, 0, Passed, 400.0),
            ],
        );
        let found = new.slower(&old);
        assert_eq!(
            found,
            [SlowerItem {
                item: 2,
                before: 100.0,
                now: 400.0
            }]
        );
    }
}
