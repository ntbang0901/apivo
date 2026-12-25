//! Các chỗ hỏng của một request, theo thứ tự chúng xảy ra.

use s1post_http::{HttpError, SendError};
use s1post_runner::{ItemOutcome, ItemReport, ScriptFailure, SendFailure, TestReport};
use s1post_script::{Phase, ScriptError, TestStatus};

pub enum Broken<'a> {
    Test(&'a TestReport, &'a ScriptError),
    Script(&'a ScriptFailure),
    /// `pm.sendRequest` không có câu trả lời.
    Send(&'a SendFailure),
    /// Chính request không có câu trả lời, kèm lý do.
    Request(String),
}

pub fn broken(report: &ItemReport) -> Vec<Broken<'_>> {
    let mut all = in_phase(report, Phase::PreRequest);
    all.extend(report.error().map(Broken::Request));
    all.extend(in_phase(report, Phase::Test));
    all
}

fn in_phase(report: &ItemReport, phase: Phase) -> Vec<Broken<'_>> {
    let tests = report.tests.iter().filter(|test| test.phase == phase);
    let tests = tests.filter_map(|test| match &test.result.status {
        TestStatus::Failed(error) => Some(Broken::Test(test, error)),
        _ => None,
    });
    let sends = report.send_failures.iter().filter(|f| f.phase == phase);
    let scripts = report.script_errors.iter().filter(|f| f.phase == phase);
    tests
        .chain(sends.map(Broken::Send))
        .chain(scripts.map(Broken::Script))
        .collect()
}

/// Request đã đi tới đâu thì hỏng.
pub fn how_it_failed(report: &ItemReport) -> &'static str {
    match &report.outcome {
        ItemOutcome::Failed(error) => how_sending_failed(error),
        _ => "Không gửi được",
    }
}

pub fn how_sending_failed(error: &SendError) -> &'static str {
    use HttpError as E;
    let answered = error.hops.last().map(|hop| hop.response.is_some());
    match (&error.error, answered) {
        (E::TooManyRedirects { .. }, _) => "Chuyển hướng mãi không xong",
        (E::Dns { .. } | E::Connect { .. } | E::Tls { .. } | E::Proxy { .. }, _)
        | (E::InvalidRequest(_) | E::File { .. }, _)
        | (_, None) => "Không gửi được",
        (_, Some(false)) => "Không nhận được câu trả lời",
        (_, Some(true)) => "Nhận chưa hết câu trả lời",
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::sample;

    #[test]
    fn a_failure_says_how_far_the_request_went() {
        let limit = Duration::from_secs(1);
        let hop = sample::hop("GET http://shop.test/a", "", 200, "", 0, 10);
        let mut unanswered = hop.clone();
        unanswered.response = None;
        for (error, hops, said) in [
            (
                HttpError::Timeout {
                    limit,
                    connecting: true,
                },
                vec![],
                "Không gửi được",
            ),
            (
                HttpError::Timeout {
                    limit,
                    connecting: false,
                },
                vec![unanswered.clone()],
                "Không nhận được câu trả lời",
            ),
            (HttpError::Closed, vec![hop], "Nhận chưa hết câu trả lời"),
            (
                HttpError::InvalidRequest(String::new()),
                vec![unanswered],
                "Không gửi được",
            ),
        ] {
            assert_eq!(how_sending_failed(&SendError { error, hops }), said);
        }
    }
}
