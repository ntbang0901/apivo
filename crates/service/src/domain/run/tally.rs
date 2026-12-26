//! Tổng kết một lần chạy.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::result::{RowOutcome, RunRow};
use crate::domain::request::{
    certificate::{CertificateProblem, CertificateView},
    report::SendReport,
};

/// Các mốc của biểu đồ thời gian, tính bằng mili giây. Cột cuối là phần còn lại.
const STEPS: [f64; 7] = [50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0];
const SLOWEST: usize = 10;
/// Số câu lỗi khác nhau được gom riêng. Câu nào cũng khác nhau thì gom không còn ích gì.
const PROBLEMS: usize = 100;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct RunSummary {
    /// `null` khi không có request nào nhận được response.
    pub times: Option<RunTimes>,
    pub buckets: Vec<TimeBucket>,
    /// `seq` của những dòng chậm nhất, chậm nhất đứng đầu.
    pub slowest: Vec<u32>,
    /// Lỗi giống nhau gom làm một, nhiều nhất đứng đầu.
    pub problems: Vec<RunProblem>,
    /// Chứng chỉ của server đã hết hạn hoặc sắp hết.
    pub certificates: Vec<RunCertificate>,
    /// Tổng số byte body đã nhận.
    pub received: u64,
    /// Số body không giữ lại vì quá lớn hoặc đã giữ quá nhiều.
    pub bodies_dropped: u32,
    /// Vì sao một phần kết quả không ghi được xuống đĩa.
    pub write_error: Option<String>,
    /// Vì sao lần chạy phải dừng giữa chừng.
    pub stopped_by: Option<String>,
}

/// Mili giây.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct RunTimes {
    pub min: f64,
    pub average: f64,
    pub median: f64,
    pub p90: f64,
    pub p95: f64,
    pub p99: f64,
    pub max: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct TimeBucket {
    /// Chậm nhất trong cột này, tính cả nó. `null` là không có giới hạn.
    pub to: Option<f64>,
    pub count: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct RunProblem {
    pub text: String,
    pub count: u32,
    /// `seq` của dòng gặp lỗi này đầu tiên.
    pub first: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct RunCertificate {
    pub host: String,
    pub subject: String,
    /// Mili giây từ 1970.
    pub valid_to: i64,
    pub expired: bool,
}

#[derive(Default)]
pub(super) struct Tally {
    /// Kèm `seq`.
    times: Vec<(f64, u32)>,
    problems: HashMap<String, RunProblem>,
    certificates: BTreeMap<(String, String), RunCertificate>,
    received: u64,
}

impl Tally {
    pub fn add(&mut self, row: &RunRow) {
        self.received += row.size;
        if row.status.is_some() {
            self.times.push((row.elapsed, row.seq));
        }
        let failed = matches!(row.outcome, RowOutcome::Failed | RowOutcome::Error);
        let Some(text) = row.problem.as_ref().filter(|_| failed) else {
            return;
        };
        if let Some(known) = self.problems.get_mut(text) {
            known.count += 1;
        } else if self.problems.len() < PROBLEMS {
            let problem = RunProblem {
                text: text.clone(),
                count: 1,
                first: row.seq,
            };
            self.problems.insert(text.clone(), problem);
        }
    }

    pub fn add_certificates(&mut self, report: &SendReport) {
        for hop in &report.hops {
            let tls = hop.connection.as_ref().and_then(|link| link.tls.as_ref());
            let certificates = tls.map(|tls| &tls.certificates[..]).unwrap_or_default();
            for certificate in certificates {
                let has = |problem| certificate.problems.contains(&problem);
                let expired = has(CertificateProblem::Expired);
                if expired || has(CertificateProblem::ExpiresSoon) {
                    self.add_certificate(&hop.url, certificate, expired);
                }
            }
        }
    }

    fn add_certificate(&mut self, url: &str, certificate: &CertificateView, expired: bool) {
        let address = url.split_once("://").map_or(url, |(_, rest)| rest);
        let host = address.split(['/', '?', '#']).next().unwrap_or_default();
        let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
        let key = (host.to_owned(), certificate.sha256.clone());
        self.certificates.entry(key).or_insert(RunCertificate {
            host: host.to_owned(),
            subject: certificate.subject.clone(),
            valid_to: certificate.valid_to,
            expired,
        });
    }

    pub fn summary(mut self) -> RunSummary {
        self.times.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut problems: Vec<_> = self.problems.into_values().collect();
        problems.sort_by_key(|problem| (std::cmp::Reverse(problem.count), problem.first));
        RunSummary {
            times: times(&self.times),
            buckets: buckets(&self.times),
            slowest: self
                .times
                .iter()
                .rev()
                .take(SLOWEST)
                .map(|(_, seq)| *seq)
                .collect(),
            problems,
            certificates: self.certificates.into_values().collect(),
            received: self.received,
            ..RunSummary::default()
        }
    }
}

/// `sorted` xếp từ nhanh tới chậm.
fn times(sorted: &[(f64, u32)]) -> Option<RunTimes> {
    let last = sorted.len().checked_sub(1)?;
    // Lấy một số đo có thật, không nội suy giữa hai số.
    let at = |part: f64| {
        let rank = (part * sorted.len() as f64).ceil() as usize;
        sorted[rank.saturating_sub(1).min(last)].0
    };
    let sum: f64 = sorted.iter().map(|(time, _)| time).sum();
    Some(RunTimes {
        min: sorted[0].0,
        average: sum / sorted.len() as f64,
        median: at(0.5),
        p90: at(0.9),
        p95: at(0.95),
        p99: at(0.99),
        max: sorted[last].0,
    })
}

fn buckets(sorted: &[(f64, u32)]) -> Vec<TimeBucket> {
    if sorted.is_empty() {
        return vec![];
    }
    let mut before = 0;
    let ends = STEPS.into_iter().map(Some).chain([None]);
    ends.map(|to| {
        let upto = match to {
            Some(to) => sorted.partition_point(|(time, _)| *time <= to),
            None => sorted.len(),
        };
        let count = (upto - before) as u32;
        before = upto;
        TimeBucket { to, count }
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(seq: u32, elapsed: f64, problem: Option<&str>) -> RunRow {
        RunRow {
            seq,
            elapsed,
            status: Some(200),
            size: 10,
            outcome: match problem {
                Some(_) => RowOutcome::Failed,
                None => RowOutcome::Passed,
            },
            problem: problem.map(str::to_owned),
            ..RunRow::default()
        }
    }

    #[test]
    fn times_are_measured_not_guessed() {
        let mut tally = Tally::default();
        for seq in 0..100 {
            tally.add(&row(seq, f64::from(100 - seq), None));
        }
        let summary = tally.summary();
        let times = summary.times.unwrap();
        assert_eq!((times.min, times.max), (1.0, 100.0));
        assert_eq!((times.median, times.p90, times.p99), (50.0, 90.0, 99.0));
        assert_eq!(times.average, 50.5);
        assert_eq!(summary.slowest[..3], [0, 1, 2]);
        let counts: Vec<u32> = summary.buckets.iter().map(|bucket| bucket.count).collect();
        assert_eq!(counts, [50, 50, 0, 0, 0, 0, 0, 0]);
        assert_eq!(summary.received, 1000);
    }

    #[test]
    fn a_run_without_answers_has_no_times() {
        let mut tally = Tally::default();
        tally.add(&RunRow {
            outcome: RowOutcome::Error,
            problem: Some("đứt".into()),
            ..RunRow::default()
        });
        let summary = tally.summary();
        assert_eq!(summary.times, None);
        assert!(summary.buckets.is_empty());
        assert_eq!(summary.problems.len(), 1);
    }

    #[test]
    fn the_same_problem_is_one_line() {
        let mut tally = Tally::default();
        for (seq, problem) in [(0, "a"), (1, "b"), (2, "b")] {
            tally.add(&row(seq, 1.0, Some(problem)));
        }
        let problems = tally.summary().problems;
        let seen = |at: usize| {
            (
                problems[at].text.as_str(),
                problems[at].count,
                problems[at].first,
            )
        };
        assert_eq!((seen(0), seen(1)), (("b", 2, 1), ("a", 1, 0)));
    }
}
