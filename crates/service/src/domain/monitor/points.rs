//! Kết quả từng lượt, và số liệu tính từ chúng.

use std::collections::HashMap;

use s1post_local::{NewPoint, PointFilter, PointRow};
use s1post_store::Doc;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{ApiError, ctx::Ctx, domain::run::result::RunTrigger};

/// Một request quá con số này thì một lượt chỉ ghi chi tiết của những request đầu.
pub(super) const MOST_ITEMS: usize = 500;
const MOST_BINS: u32 = 120;

/// Một lượt của monitor kết thúc ra sao.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum PointOutcome {
    #[default]
    Passed,
    /// Có test hỏng.
    Failed,
    /// Không gửi được, hoặc script lỗi.
    Error,
    TimedOut,
    /// Không chạy được: thiếu thứ monitor cần mà không có ai để hỏi.
    Blocked,
    /// Người dùng dừng, hoặc app tắt giữa chừng.
    Stopped,
    /// Lượt theo lịch không chạy vì máy tắt, ngủ, app đóng hay lượt trước chưa xong.
    Missed,
    /// Máy không có mạng.
    Offline,
    /// Máy ngủ giữa lúc đang chạy.
    Slept,
}

impl PointOutcome {
    pub fn name(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
            Self::Error => "error",
            Self::TimedOut => "timedOut",
            Self::Blocked => "blocked",
            Self::Stopped => "stopped",
            Self::Missed => "missed",
            Self::Offline => "offline",
            Self::Slept => "slept",
        }
    }

    fn read(name: &str) -> Self {
        serde_json::from_value(name.into()).unwrap_or(Self::Error)
    }

    /// Monitor đang hỏng, khác với một lượt không nói được gì về nó.
    pub fn is_failure(self) -> bool {
        matches!(
            self,
            Self::Failed | Self::Error | Self::TimedOut | Self::Blocked
        )
    }
}

/// ID request, mã trả về, mili giây, kết quả.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PointItem(pub String, pub Option<u16>, pub u32, pub PointOutcome);

#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MonitorPoint {
    pub id: i64,
    /// Lần chạy còn xem được chi tiết. `null` khi lượt này không gửi gì.
    pub run: Option<i64>,
    pub at: i64,
    /// Mốc giờ theo lịch mà lượt này phục vụ.
    pub slot: Option<i64>,
    pub trigger: RunTrigger,
    pub outcome: PointOutcome,
    /// Chuyện chính đã xảy ra, rỗng khi mọi thứ đạt.
    pub note: String,
    /// Mili giây.
    pub elapsed: u32,
    pub requests: u32,
    /// Số request hỏng.
    pub bad: u32,
    pub tests: u32,
    pub tests_failed: u32,
    /// Mili giây trung bình chờ server.
    pub average: Option<u32>,
    pub items: Vec<PointItem>,
}

impl MonitorPoint {
    pub fn read(row: PointRow) -> Self {
        let point = row.point;
        Self {
            id: row.id,
            run: point.run,
            at: point.at,
            slot: point.slot,
            trigger: serde_json::from_value(point.trigger.into()).unwrap_or_default(),
            outcome: PointOutcome::read(&point.outcome),
            note: point.note,
            elapsed: point.elapsed,
            requests: point.requests,
            bad: point.bad,
            tests: point.tests,
            tests_failed: point.tests_failed,
            average: point.average,
            items: serde_json::from_str(&point.items).unwrap_or_default(),
        }
    }

    pub(super) fn record(&self) -> Result<NewPoint, ApiError> {
        Ok(NewPoint {
            run: self.run,
            at: self.at,
            slot: self.slot,
            trigger: self.trigger.name().into(),
            outcome: self.outcome.name().into(),
            note: self.note.clone(),
            elapsed: self.elapsed,
            requests: self.requests,
            bad: self.bad,
            tests: self.tests,
            tests_failed: self.tests_failed,
            average: self.average,
            items: serde_json::to_string(&self.items)?,
        })
    }
}

#[derive(Deserialize, TS)]
#[ts(optional_fields)]
pub(super) struct ReadPoints {
    id: String,
    /// Mili giây, tính cả mốc này.
    from: Option<i64>,
    /// Mili giây, không tính mốc này.
    to: Option<i64>,
    /// Chỉ những lượt cũ hơn lượt có ID này.
    before: Option<i64>,
    limit: Option<u32>,
    outcomes: Option<Vec<PointOutcome>>,
    triggers: Option<Vec<RunTrigger>>,
    /// Chỉ những lượt có request này.
    request: Option<String>,
}

/// Mới đứng trước.
pub(super) async fn points(ctx: Ctx, params: ReadPoints) -> Result<Vec<MonitorPoint>, ApiError> {
    ctx.blocking(move |ctx| {
        let outcomes = params.outcomes.unwrap_or_default();
        let triggers = params.triggers.unwrap_or_default();
        let filter = PointFilter {
            from: params.from,
            to: params.to,
            before: params.before,
            // Lọc theo request thì phải đọc rồi mới biết lượt nào được tính.
            limit: params.limit.filter(|_| params.request.is_none()),
            outcomes: outcomes.iter().map(|one| one.name().into()).collect(),
            triggers: triggers.iter().map(|one| one.name().into()).collect(),
        };
        let rows = ctx.db().points(&ctx.space()?.id, &params.id, &filter)?;
        let mut found: Vec<MonitorPoint> = rows.into_iter().map(MonitorPoint::read).collect();
        if let Some(request) = &params.request {
            found.retain(|point| point.items.iter().any(|item| item.0 == *request));
            found.truncate(params.limit.map_or(usize::MAX, |limit| limit as usize));
        }
        Ok(found)
    })
    .await
}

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

impl Tally {
    fn add(&mut self, point: &MonitorPoint) {
        match point.outcome {
            PointOutcome::Missed => self.numbers.missed += 1,
            PointOutcome::Stopped | PointOutcome::Offline | PointOutcome::Slept => {}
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

pub(super) fn average(times: &[u32]) -> Option<u32> {
    let count = u64::try_from(times.len()).ok().filter(|&count| count > 0)?;
    let total: u64 = times.iter().map(|&time| u64::from(time)).sum();
    u32::try_from(total / count).ok()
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
