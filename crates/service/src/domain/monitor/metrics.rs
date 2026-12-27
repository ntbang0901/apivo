//! Số liệu của những lượt trong một khoảng.

use std::collections::HashMap;

use s1post_local::PointFilter;
use s1post_store::Doc;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::points::{MonitorPoint, PointItem, PointOutcome, average};
use crate::{ApiError, ctx::Ctx};

const MOST_BINS: u32 = 120;

#[derive(Deserialize, TS)]
pub(super) struct MetricsParams {
    id: String,
    from: i64,
    to: i64,
    /// Số khoảng chia đều, tối đa 120.
    bins: u32,
}

/// Số liệu của những lượt trong một khoảng.
#[derive(Clone, Debug, Default, Serialize, TS)]
pub(super) struct MetricsNumbers {
    /// Số lượt đã thật sự gửi.
    runs: u32,
    /// Số lượt monitor hỏng, kể cả lượt bị chặn.
    failed: u32,
    /// Số lượt theo lịch không chạy.
    missed: u32,
    /// Mili giây chờ server, tính trên mọi request.
    average: Option<u32>,
    p95: Option<u32>,
}

#[derive(Serialize, TS)]
pub(super) struct MetricsBin {
    /// Mili giây bắt đầu khoảng này.
    at: i64,
    numbers: MetricsNumbers,
}

#[derive(Serialize, TS)]
pub(super) struct RequestMetrics {
    id: String,
    /// Rỗng khi request không còn trong workspace.
    name: String,
    runs: u32,
    failed: u32,
    median: Option<u32>,
    p95: Option<u32>,
}

#[derive(Serialize, TS)]
pub(super) struct MonitorMetrics {
    total: MetricsNumbers,
    bins: Vec<MetricsBin>,
    /// Hỏng nhiều đứng trước, rồi tới chậm nhất.
    requests: Vec<RequestMetrics>,
}

#[derive(Default)]
struct Tally {
    numbers: MetricsNumbers,
    times: Vec<u32>,
}

/// Lượt bị dừng hay hỏng vì chính máy này thì không nói gì về server.
fn says_nothing(outcome: PointOutcome) -> bool {
    matches!(
        outcome,
        PointOutcome::Stopped | PointOutcome::Offline | PointOutcome::Slept
    )
}

impl Tally {
    fn add(&mut self, point: &MonitorPoint) {
        match point.outcome {
            PointOutcome::Missed => self.numbers.missed += 1,
            outcome if says_nothing(outcome) => {}
            outcome => {
                self.numbers.runs += u32::from(point.run.is_some());
                self.numbers.failed += u32::from(outcome.is_failure());
                self.times.extend(
                    point
                        .items
                        .iter()
                        .filter(|item| item.1.is_some())
                        .map(|item| item.2),
                );
            }
        }
    }

    fn done(mut self) -> MetricsNumbers {
        self.times.sort_unstable();
        MetricsNumbers {
            average: average(&self.times),
            p95: percentile(&self.times, 95),
            ..self.numbers
        }
    }
}

/// `sorted` phải xếp tăng dần.
fn percentile(sorted: &[u32], percent: usize) -> Option<u32> {
    let rank = (sorted.len() * percent).div_ceil(100);
    sorted.get(rank.checked_sub(1)?).copied()
}

pub(super) async fn metrics(ctx: Ctx, params: MetricsParams) -> Result<MonitorMetrics, ApiError> {
    let MetricsParams { id, from, to, bins } = params;
    if to <= from {
        return Err(ApiError::invalid(
            "khoảng thời gian phải kết thúc sau khi bắt đầu",
        ));
    }
    let bins = bins.clamp(1, MOST_BINS);
    // Mọi request của workspace, vì những lượt cũ có thể đã gửi request monitor nay không chạy nữa.
    let names: HashMap<String, String> = ctx
        .files(|files| {
            let all = files
                .entries()
                .filter_map(|entry| match entry.doc.as_ref() {
                    Doc::Request(request) => Some((entry.id.clone(), request.name.clone())),
                    _ => None,
                });
            Ok(all.collect())
        })
        .await?;
    ctx.blocking(move |ctx| {
        let filter = PointFilter {
            from: Some(from),
            to: Some(to),
            ..PointFilter::default()
        };
        let rows = ctx.db().points(&ctx.space()?.id, &id, &filter)?;
        let width = ((to - from) / i64::from(bins)).max(1);
        let mut total = Tally::default();
        let mut spans: Vec<Tally> = (0..bins).map(|_| Tally::default()).collect();
        let mut requests: HashMap<String, (u32, u32, Vec<u32>)> = HashMap::new();
        for point in rows.into_iter().map(MonitorPoint::read) {
            total.add(&point);
            let span = usize::try_from((point.at - from) / width).unwrap_or_default();
            if let Some(span) = spans.get_mut(span.min(bins as usize - 1)) {
                span.add(&point);
            }
            if says_nothing(point.outcome) {
                continue;
            }
            for PointItem(request, status, elapsed, outcome) in point.items {
                let found = requests.entry(request).or_default();
                found.0 += 1;
                found.1 += u32::from(outcome.is_failure());
                if status.is_some() {
                    found.2.push(elapsed);
                }
            }
        }
        let mut requests: Vec<RequestMetrics> = requests
            .into_iter()
            .map(|(id, (runs, failed, mut times))| {
                times.sort_unstable();
                RequestMetrics {
                    name: names.get(&id).cloned().unwrap_or_default(),
                    id,
                    runs,
                    failed,
                    median: percentile(&times, 50),
                    p95: percentile(&times, 95),
                }
            })
            .collect();
        requests.sort_by(|a, b| (b.failed, b.p95, &a.name).cmp(&(a.failed, a.p95, &b.name)));
        Ok(MonitorMetrics {
            total: total.done(),
            bins: (0..)
                .zip(spans)
                .map(|(index, span): (i64, Tally)| MetricsBin {
                    at: from + index * width,
                    numbers: span.done(),
                })
                .collect(),
            requests,
        })
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ninety_fifth_percentile_is_one_of_the_values() {
        assert_eq!(percentile(&[], 95), None);
        assert_eq!(percentile(&[7], 95), Some(7));
        let many: Vec<u32> = (1..=20).collect();
        assert_eq!(percentile(&many, 95), Some(19));
        assert_eq!(percentile(&many, 50), Some(10));
        assert_eq!(average(&many), Some(10));
    }
}
