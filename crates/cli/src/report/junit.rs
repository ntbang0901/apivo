//! File JUnit XML cho Jenkins, GitLab và các công cụ CI khác.

use std::{fmt::Write, slice, time::Duration};

use s1post_runner::{ItemOutcome, ItemReport};
use s1post_script::{Phase, ScriptError, TestStatus};

use super::RunRecord;
use crate::{
    clock::iso,
    ledger::{ItemRecord, phase_name, place},
    masks::Masks,
};

pub fn write(runs: &[RunRecord], masks: &Masks) -> String {
    let suites: Vec<_> = runs
        .iter()
        .flat_map(|run| {
            let done = run.results.items.iter();
            done.map(|record| Suite::new(record, masks))
                .chain(Suite::cut_off(run, masks))
        })
        .collect();
    let sum = |count: fn(&Suite) -> usize| suites.iter().map(count).sum::<usize>();
    let elapsed: Duration = runs.iter().map(|run| run.elapsed).sum();
    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    let _ = writeln!(
        xml,
        "<testsuites name=\"s1post\" tests=\"{}\" failures=\"{}\" errors=\"{}\" time=\"{:.3}\">",
        sum(|suite| suite.cases.len()),
        sum(|suite| suite.count("failure")),
        sum(|suite| suite.count("error")),
        elapsed.as_secs_f64(),
    );
    suites.iter().for_each(|suite| suite.write(&mut xml));
    xml.push_str("</testsuites>\n");
    xml
}

const SEND: &str = "Gửi request";

/// Một request trong một vòng lặp.
struct Suite {
    name: String,
    /// Công cụ CI nhận ra cùng một test qua các lần chạy nhờ tên này cộng với tên test.
    class: String,
    timestamp: String,
    time: f64,
    cases: Vec<Case>,
    warnings: Vec<String>,
}

struct Case {
    name: String,
    problem: Option<Problem>,
}

struct Problem {
    /// `failure` là điều kiện không đạt, `error` là không kiểm tra được, `skipped` là bỏ qua.
    tag: &'static str,
    kind: String,
    message: String,
    detail: String,
}

impl Suite {
    fn new(record: &ItemRecord, masks: &Masks) -> Self {
        let report = &record.report;
        let round = match report.iteration {
            0 => String::new(),
            iteration => format!(" (vòng {})", iteration + 1),
        };
        let class = [&report.item.parents[..], slice::from_ref(&report.item.name)].concat();
        Self {
            name: masks.text(&(place(&report.item) + &round)),
            class: masks.text(&(class.join(".") + &round)),
            timestamp: iso(report.started_at),
            time: report.elapsed.as_secs_f64(),
            cases: cases(report, masks),
            warnings: report.warnings.iter().map(|w| masks.text(w)).collect(),
        }
    }

    /// Lần chạy bị cắt ngang phải có một lỗi, nếu không CI thấy mọi test đã chạy đều đạt.
    fn cut_off(run: &RunRecord, masks: &Masks) -> Option<Self> {
        let reason = run.cut_off()?;
        let running = run.results.running.as_ref();
        let collection = &run.collection.name;
        let ended_at = run.started_at + run.elapsed;
        let started_at = running.map_or(ended_at, |running| running.started_at);
        let class = running.map(|running| {
            let parents = running.item.parents.join(".");
            format!("{parents}.{}", running.item.name)
        });
        Some(Self {
            name: masks.text(&running.map_or(collection.clone(), |r| place(&r.item))),
            class: masks.text(class.as_ref().unwrap_or(collection)),
            timestamp: iso(started_at),
            time: ended_at
                .duration_since(started_at)
                .unwrap_or_default()
                .as_secs_f64(),
            cases: vec![Case {
                name: SEND.to_owned(),
                problem: Some(unanswered("Interrupted", &reason, masks)),
            }],
            warnings: vec![],
        })
    }

    fn count(&self, tag: &str) -> usize {
        let problems = self.cases.iter().filter_map(|case| case.problem.as_ref());
        problems.filter(|problem| problem.tag == tag).count()
    }

    fn write(&self, xml: &mut String) {
        let _ = writeln!(
            xml,
            "  <testsuite name=\"{}\" timestamp=\"{}\" tests=\"{}\" failures=\"{}\" errors=\"{}\" skipped=\"{}\" time=\"{:.3}\">",
            escape(&self.name),
            self.timestamp,
            self.cases.len(),
            self.count("failure"),
            self.count("error"),
            self.count("skipped"),
            self.time,
        );
        for (index, case) in self.cases.iter().enumerate() {
            // Thời gian là của cả request nên chỉ ghi một lần, nếu không CI cộng lại sẽ ra gấp nhiều lần.
            let time = if index == 0 { self.time } else { 0.0 };
            let _ = write!(
                xml,
                "    <testcase name=\"{}\" classname=\"{}\" time=\"{time:.3}\"",
                escape(&case.name),
                escape(&self.class),
            );
            match &case.problem {
                None => xml.push_str("/>\n"),
                Some(problem) if problem.tag == "skipped" => {
                    xml.push_str("><skipped/></testcase>\n");
                }
                Some(problem) => {
                    let _ = writeln!(
                        xml,
                        ">\n      <{tag} type=\"{}\" message=\"{}\">{}</{tag}>\n    </testcase>",
                        escape(&problem.kind),
                        escape(&problem.message),
                        escape(&problem.detail),
                        tag = problem.tag,
                    );
                }
            }
        }
        if !self.warnings.is_empty() {
            let text = escape(&self.warnings.join("\n"));
            let _ = writeln!(xml, "    <system-out>{text}</system-out>");
        }
        xml.push_str("  </testsuite>\n");
    }
}

fn cases(report: &ItemReport, masks: &Masks) -> Vec<Case> {
    let problem = |tag, error: &ScriptError| Problem {
        tag,
        kind: masks.text(&error.name),
        message: masks.text(&error.message),
        detail: masks.text(error.stack.as_deref().unwrap_or_default()),
    };
    let mut cases = vec![];
    for phase in [Phase::PreRequest, Phase::Test] {
        if phase == Phase::Test
            && let Some(reason) = report.error()
        {
            let kind = match &report.outcome {
                ItemOutcome::Failed(error) => error.error.code(),
                _ => "NotSent",
            };
            cases.push(Case {
                name: SEND.to_owned(),
                problem: Some(unanswered(kind, &reason, masks)),
            });
        }
        let tests = report.tests.iter().filter(|test| test.phase == phase);
        cases.extend(tests.map(|test| Case {
            name: masks.text(&test.result.name),
            problem: match &test.result.status {
                TestStatus::Passed => None,
                TestStatus::Failed(error) => Some(problem("failure", error)),
                TestStatus::Skipped => Some(skipped()),
            },
        }));
        let when = phase_name(phase);
        let sends = report.send_failures.iter().filter(|f| f.phase == phase);
        cases.extend(sends.map(|failure| Case {
            name: masks.text(&format!("Script {when} gửi {}", failure.request)),
            problem: Some(unanswered(
                failure.code.unwrap_or("NotSent"),
                &failure.reason,
                masks,
            )),
        }));
        let scripts = report.script_errors.iter().filter(|f| f.phase == phase);
        cases.extend(scripts.map(|failure| Case {
            name: masks.text(&format!("Script {when} của \"{}\"", failure.owner)),
            problem: Some(problem("error", &failure.error)),
        }));
    }
    if cases.is_empty() {
        // Request không có test vẫn cần một dòng: Jenkins coi file không có test nào là lỗi.
        cases.push(Case {
            name: SEND.to_owned(),
            problem: matches!(report.outcome, ItemOutcome::Skipped).then(skipped),
        });
    }
    cases
}

fn unanswered(kind: &str, reason: &str, masks: &Masks) -> Problem {
    Problem {
        tag: "error",
        kind: kind.to_owned(),
        message: masks.text(reason),
        detail: String::new(),
    }
}

fn skipped() -> Problem {
    Problem {
        tag: "skipped",
        kind: String::new(),
        message: String::new(),
        detail: String::new(),
    }
}

/// XML 1.0 cấm hầu hết ký tự điều khiển, kể cả khi đã mã hóa.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\n' => out.push_str("&#10;"),
            '\t' => out.push_str("&#9;"),
            c if c.is_control() || matches!(c, '\u{fffe}' | '\u{ffff}') => out.push('\u{fffd}'),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use s1post_runner::Redactor;

    use super::*;
    use crate::sample;

    #[test]
    fn every_result_has_a_line_that_ci_understands() {
        let masks = Masks::new(Redactor::new());
        let xml = write(&[sample::run_record()], &masks);
        assert_eq!(
            xml,
            r#"<?xml version="1.0" encoding="UTF-8"?>
<testsuites name="s1post" tests="6" failures="1" errors="2" time="0.150">
  <testsuite name="Đăng nhập" timestamp="2025-01-02T03:04:05.000Z" tests="1" failures="0" errors="0" skipped="0" time="0.030">
    <testcase name="có token" classname="Cửa hàng.Đăng nhập" time="0.030"/>
    <system-out>biến chưa khai báo: page</system-out>
  </testsuite>
  <testsuite name="Đơn hàng / Xem đơn" timestamp="2025-01-02T03:04:06.000Z" tests="3" failures="1" errors="1" skipped="1" time="0.030">
    <testcase name="trả về &lt;200&gt;" classname="Cửa hàng.Đơn hàng.Xem đơn" time="0.030">
      <failure type="AssertionError" message="expected 404 to equal 200">AssertionError: expected 404 to equal 200&#10;    at Đơn hàng/test:3:5</failure>
    </testcase>
    <testcase name="có đơn" classname="Cửa hàng.Đơn hàng.Xem đơn" time="0.000"><skipped/></testcase>
    <testcase name="Script test của &quot;Đơn hàng&quot;" classname="Cửa hàng.Đơn hàng.Xem đơn" time="0.000">
      <error type="TypeError" message="x is not a function">TypeError: x is not a function&#10;    at Đơn hàng/test:3:5</error>
    </testcase>
  </testsuite>
  <testsuite name="Đơn hàng / Xóa đơn" timestamp="2025-01-02T03:04:07.000Z" tests="1" failures="0" errors="1" skipped="0" time="0.030">
    <testcase name="Gửi request" classname="Cửa hàng.Đơn hàng.Xóa đơn" time="0.030">
      <error type="ECONNRESET" message="server đóng kết nối trước khi trả lời xong"></error>
    </testcase>
  </testsuite>
  <testsuite name="Dọn" timestamp="2025-01-02T03:04:08.000Z" tests="1" failures="0" errors="0" skipped="1" time="0.030">
    <testcase name="Gửi request" classname="Cửa hàng.Dọn" time="0.030"><skipped/></testcase>
  </testsuite>
</testsuites>
"#
        );
    }

    #[test]
    fn characters_that_break_xml_are_replaced() {
        assert_eq!(
            escape("a\u{0}\u{b}\u{ffff}<&>\"'\n"),
            "a\u{fffd}\u{fffd}\u{fffd}&lt;&amp;&gt;&quot;'&#10;"
        );
    }
}
