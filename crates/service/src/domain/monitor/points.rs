//! Kết quả từng lượt, và số liệu tính từ chúng.

use s1post_local::{NewPoint, PointFilter, PointRow};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{ApiError, ctx::Ctx, domain::run::result::RunTrigger};

/// Một request quá con số này thì một lượt chỉ ghi chi tiết của những request đầu.
pub(super) const MOST_ITEMS: usize = 500;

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

pub(super) fn average(times: &[u32]) -> Option<u32> {
    let count = u64::try_from(times.len()).ok().filter(|&count| count > 0)?;
    let total: u64 = times.iter().map(|&time| u64::from(time)).sum();
    u32::try_from(total / count).ok()
}
