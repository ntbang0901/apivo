//! In diễn biến và kết quả của lần chạy ra terminal.

use std::{
    io::Write,
    path::PathBuf,
    sync::{Mutex, PoisonError},
    time::{Duration, SystemTime},
};

use s1post_core::{Body, Exchange, Headers, Hop, Part, Response, Timings};
use s1post_runner::{
    Delivery, Event, ItemOutcome, ItemReport, Listener, RunEnd, Source, hops, reason_phrase,
};
use s1post_script::{LogLevel, ScriptError, TestResult, TestStatus};

use time::UtcOffset;

use super::RunRecord;
use crate::{
    broken::{how_it_failed, how_sending_failed},
    clock,
    ledger::{Results, console_text, phase_name, place},
    masks::Masks,
    text::{Mark, Style, Tone, clean, decode, size, time},
};

/// Body dài hơn thế này bị cắt khi in kèm --verbose.
const LONGEST_BODY: usize = 20_000;

/// Những phần người dùng muốn bỏ hay thêm bằng cờ `--reporter-cli-*`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Trim {
    pub no_banner: bool,
    pub no_console: bool,
    pub no_tests: bool,
    pub no_passed_tests: bool,
    pub no_summary: bool,
    pub no_failures: bool,
    /// Ghi giờ của máy ở trước mỗi lượt gửi.
    pub clock: Option<UtcOffset>,
}

pub struct Terminal {
    out: Mutex<Box<dyn Write + Send>>,
    style: Style,
    verbose: bool,
    masks: Masks,
    pub trim: Trim,
}

impl Terminal {
    pub fn new(out: Box<dyn Write + Send>, style: Style, verbose: bool, masks: Masks) -> Self {
        Self {
            out: Mutex::new(out),
            style,
            verbose,
            masks,
            trim: Trim::default(),
        }
    }

    /// Không báo lỗi khi terminal đã đóng, ví dụ khi người dùng nối với `head`.
    pub fn print(&self, text: &str) {
        let mut out = self.out.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = writeln!(out, "{text}");
    }

    /// Che bí mật và bỏ ký tự điều khiển. Mọi chữ không do chương trình này viết đều phải đi qua đây.
    fn safe(&self, text: &str) -> String {
        clean(&self.masks.text(text)).into_owned()
    }

    /// Tên chỉ được nằm trên một dòng, nếu không thì phần sau trông như một dòng kết quả khác.
    fn name(&self, text: &str) -> String {
        self.safe(text).replace(['\n', '\t'], " ")
    }

    fn line(&self, tone: Tone, text: &str) {
        self.print(&indented(2, &self.style.paint(tone, text)));
    }

    fn dot(&self) -> String {
        format!(" {} ", self.style.mark(Mark::Dot))
    }

    fn started(&self, collection: &str, iterations: u32, requests: usize) {
        if self.trim.no_banner {
            return;
        }
        let mut parts = vec![
            self.style.paint(Tone::Strong, &self.name(collection)),
            format!("{requests} request"),
        ];
        if iterations > 1 {
            parts.push(format!("{iterations} vòng"));
        }
        self.print(&parts.join(&self.dot()));
    }

    /// `answer_elsewhere` bỏ body của câu trả lời cuối cùng, vì nơi khác sẽ in nó.
    pub fn traffic(&self, source: Source, result: &Delivery, answer_elsewhere: bool) {
        let hops = hops(result);
        let last = hops.len().saturating_sub(1);
        for (index, hop) in hops.into_iter().enumerate() {
            let label = match source {
                Source::Request if index == 0 => String::new(),
                Source::Request => self.sub(""),
                Source::Login => self.sub("đăng nhập "),
                Source::Script => self.sub("script gửi "),
                Source::Nested => self.sub("runRequest "),
            };
            let now = self.trim.clock.map(|offset| {
                let now = clock::time_of_day(SystemTime::now(), offset);
                self.style.paint(Tone::Dim, &format!("[{now}] "))
            });
            let now = now.unwrap_or_default();
            self.print(&format!("  {now}{label}{}", self.hop(hop)));
            if self.verbose {
                self.messages(hop, answer_elsewhere && index == last);
            }
        }
        if let (Err(error), true) = (result, source != Source::Request) {
            let how = how_sending_failed(error);
            let text = format!("{how}: {}", self.safe(&error.to_string()));
            self.line(Tone::Warn, &text);
        }
    }

    fn sub(&self, what: &str) -> String {
        format!("{} {what}", self.style.mark(Mark::Sub))
    }

    fn hop(&self, hop: &Hop) -> String {
        let request = &hop.request;
        let mut parts = vec![format!(
            "{} {}",
            self.style.paint(Tone::Strong, &self.safe(&request.method)),
            self.url(&request.url.to_string())
        )];
        if let Some(response) = &hop.response {
            parts.push(self.status(response.status, &response.reason));
        }
        parts.push(time(hop.timings.total));
        if let Some(response) = &hop.response {
            parts.push(size(response.body_bytes));
        }
        parts.join(&self.dot())
    }

    fn url(&self, url: &str) -> String {
        clean(&self.masks.url(url)).into_owned()
    }

    /// Dòng trạng thái của câu trả lời, kèm địa chỉ cuối cùng nếu đã bị chuyển hướng.
    pub fn status_line(&self, exchange: &Exchange) {
        if exchange.hops().count() > 1 {
            let url = self.url(&exchange.last().request.url.to_string());
            let text = format!("{} đã chuyển hướng tới {url}", self.style.mark(Mark::Sub));
            self.print(&self.style.paint(Tone::Dim, &text));
        }
        let response = exchange.response();
        let status = self.status(response.status, &response.reason);
        let parts = [
            format!("{} {status}", response.version),
            time(exchange.total_time()),
            size(response.body_bytes),
        ];
        self.print(&parts.join(&self.dot()));
    }

    pub fn headers(&self, response: &Response) {
        for header in &response.headers {
            let [name, value] = self.masks.header(header);
            let name = self.style.paint(Tone::Key, &clean(&name));
            self.print(&format!("{name}: {}", clean(&value)));
        }
    }

    fn status(&self, status: u16, reason: &str) -> String {
        let reason = match reason {
            // HTTP/2 không gửi phần chữ.
            "" => reason_phrase(status).to_owned(),
            reason => self.safe(reason),
        };
        let tone = match status {
            200..=299 => Tone::Good,
            400.. => Tone::Bad,
            _ => Tone::Key,
        };
        self.style
            .paint(tone, format!("{status} {reason}").trim_end())
    }

    fn messages(&self, hop: &Hop, without_answer: bool) {
        let request = &hop.request;
        let target = self.masks.url(&request.url.target());
        let start = format!("{} {target} {}", request.method, request.version);
        self.message('>', &start, &request.headers, &sent_text(&request.body));
        if let Some(response) = &hop.response {
            let start = format!(
                "{} {} {}",
                response.version, response.status, response.reason
            );
            let body = if without_answer {
                String::new()
            } else {
                body_text(&response.body, response.headers.get("Content-Type"))
            };
            self.message('<', start.trim_end(), &response.headers, &body);
        }
        self.print(&format!("  {}", self.steps(&hop.timings)));
    }

    fn message(&self, side: char, start: &str, headers: &Headers, body: &str) {
        let mut lines = vec![self.safe(start)];
        for header in headers {
            let line = self.masks.header(header).join(": ");
            lines.push(clean(&line).into_owned());
        }
        if !body.is_empty() {
            lines.push(String::new());
            // Che trước khi cắt, nếu không thì nửa đầu của một bí mật nằm ngay chỗ cắt sẽ lộ ra.
            let body = shorten(&clean(&self.masks.body(body)));
            lines.extend(body.lines().map(str::to_owned));
        }
        for line in lines {
            let text = format!("{side} {line}");
            self.line(Tone::Dim, text.trim_end());
        }
    }

    fn steps(&self, timings: &Timings) -> String {
        let steps = [
            ("DNS", timings.dns),
            ("kết nối", timings.tcp),
            ("TLS", timings.tls),
            ("gửi", Some(timings.send)),
            ("chờ", Some(timings.wait)),
            ("tải", Some(timings.download)),
        ];
        let known = steps
            .into_iter()
            .filter_map(|(name, spent)| Some((name, spent?)));
        let texts: Vec<_> = known
            .map(|(name, spent)| format!("{name} {}", time(spent)))
            .collect();
        self.style.paint(Tone::Dim, &texts.join(&self.dot()))
    }

    fn test(&self, result: &TestResult) {
        let is_passed = result.status == TestStatus::Passed;
        if self.trim.no_tests || (is_passed && self.trim.no_passed_tests) {
            return;
        }
        let name = self.name(&result.name);
        match &result.status {
            TestStatus::Passed => {
                let mark = self.style.paint(Tone::Good, self.style.mark(Mark::Pass));
                self.print(&indented(2, &format!("{mark} {name}")));
            }
            TestStatus::Skipped => {
                let text = format!("{} {name} (bỏ qua)", self.style.mark(Mark::Skip));
                self.line(Tone::Dim, &text);
            }
            TestStatus::Failed(error) => {
                let text = format!("{} {name}", self.style.mark(Mark::Fail));
                self.line(Tone::Bad, &text);
                self.script_error(error);
            }
        }
    }

    fn script_error(&self, error: &ScriptError) {
        self.print(&indented(4, &self.safe(&error.to_string())));
        let stack = error.stack.as_deref().unwrap_or_default();
        let place = stack.lines().map(str::trim).find(|l| l.starts_with("at "));
        if let Some(place) = place {
            let place = self.style.paint(Tone::Dim, &self.safe(place));
            self.print(&indented(4, &place));
        }
    }

    fn console(&self, level: LogLevel, text: &str) {
        if self.trim.no_console {
            return;
        }
        let (name, tone) = match level {
            LogLevel::Log => ("log", Tone::Dim),
            LogLevel::Info => ("info", Tone::Key),
            LogLevel::Warn => ("warn", Tone::Warn),
            LogLevel::Error => ("error", Tone::Bad),
            LogLevel::Debug => ("debug", Tone::Dim),
        };
        let text = clean(&self.masks.body(text)).into_owned();
        self.print(&indented(
            2,
            &format!("{} {text}", self.style.paint(tone, name)),
        ));
    }

    pub fn warning(&self, text: &str) {
        self.line(Tone::Warn, &format!("! {}", self.safe(text)));
    }

    pub fn finished(&self, report: &ItemReport) {
        match &report.outcome {
            ItemOutcome::Skipped => {
                let text = format!("{} script bỏ qua request này", self.style.mark(Mark::Skip));
                self.line(Tone::Dim, &text);
            }
            ItemOutcome::Preview(request) => {
                self.line(Tone::Strong, "Chưa gửi, chỉ xem trước:");
                let target = self.masks.url(&request.url.target());
                let start = format!("{} {target} HTTP/1.1", request.method);
                let mut headers = Headers::new();
                if !request.headers.contains("Host") {
                    headers.push("Host", request.url.host_header());
                }
                for header in &request.headers {
                    headers.push(&header.name, &header.value);
                }
                self.message('>', &start, &headers, &sent_text(&request.body));
            }
            _ => {}
        }
        if let Some(reason) = report.error() {
            let mark = self.style.mark(Mark::Fail);
            let how = how_it_failed(report);
            let text = format!("{mark} {how}: {}", self.safe(&reason));
            self.line(Tone::Bad, &text);
        }
        for problem in &report.script_errors {
            let phase = phase_name(problem.phase);
            let owner = self.name(&problem.owner);
            self.line(Tone::Bad, &format!("! Script {phase} của \"{owner}\" lỗi"));
            self.script_error(&problem.error);
        }
    }

    /// `end` là `None` khi người dùng dừng giữa chừng.
    pub fn summary(&self, results: &Results, end: Option<RunEnd>, elapsed: Duration) {
        if !self.trim.no_summary {
            self.numbers(results, end, elapsed);
        }
        if !self.trim.no_failures {
            self.failures(results);
        }
    }

    fn numbers(&self, results: &Results, end: Option<RunEnd>, elapsed: Duration) {
        let stats = &results.stats;
        let passed = results.failures.is_empty() && end == Some(RunEnd::Completed);
        let verdict = match (passed, stats.previews) {
            (true, 0) => self.style.paint(Tone::Good, "ĐẠT"),
            (true, _) => self.style.paint(Tone::Strong, "CHƯA GỬI GÌ"),
            (false, _) => self.style.paint(Tone::Bad, "HỎNG"),
        };
        let mut head = vec![
            verdict,
            format!("{} vòng", stats.iterations.total),
            time(elapsed),
        ];
        head.extend(match end {
            Some(RunEnd::Completed) => None,
            Some(RunEnd::StoppedOnFailure) => Some("dừng ở chỗ hỏng đầu tiên".to_owned()),
            Some(RunEnd::TimedOut) => Some("hết giờ nên dừng giữa chừng".to_owned()),
            None => Some("bị dừng giữa chừng".to_owned()),
        });
        self.print("");
        self.print(&head.join(&self.dot()));

        let row = |name: &str, text: String| self.print(&format!("  {name}  {text}"));
        let counted = |total: u64, failed: u64, skipped: u64| {
            let mut text = total.to_string();
            if failed > 0 {
                text += &format!(
                    ", {}",
                    self.style.paint(Tone::Bad, &format!("hỏng {failed}"))
                );
            }
            if skipped > 0 {
                text += &format!(", bỏ qua {skipped}");
            }
            text
        };
        let requests = stats.requests;
        row(
            "Request",
            counted(requests.total, requests.failed, stats.skipped_requests),
        );
        if stats.tests.total + stats.skipped_tests > 0 {
            let tests = stats.tests;
            row(
                "Test   ",
                counted(tests.total, tests.failed, stats.skipped_tests),
            );
        }
        if stats.script_errors > 0 {
            let text = format!("lỗi {}", stats.script_errors);
            row("Script ", self.style.paint(Tone::Bad, &text));
        }
        if stats.received > 0 {
            row(
                "Trả lời",
                format!(
                    "trung bình {}, nhanh nhất {}, chậm nhất {}, nhận {}",
                    time(stats.times.average()),
                    time(stats.times.min),
                    time(stats.times.max),
                    size(stats.received)
                ),
            );
        }
    }

    /// Tổng kết khi chạy nhiều collection. `unrun` là tên những collection chưa tới lượt.
    pub fn totals(&self, runs: &[RunRecord], unrun: &[String]) {
        if runs.len() + unrun.len() < 2 {
            return;
        }
        let passed = runs.iter().filter(|run| run.passed()).count();
        self.print("");
        self.print(&format!(
            "Tổng cộng {} collection, {passed} đạt, {} hỏng",
            runs.len(),
            runs.len() - passed
        ));
        if !unrun.is_empty() {
            let names: Vec<_> = unrun.iter().map(|name| self.name(name)).collect();
            self.print(&format!("Chưa chạy: {}", names.join(", ")));
        }
    }

    pub fn written(&self, files: &[PathBuf]) {
        if files.is_empty() {
            return;
        }
        self.print("");
        self.print("Đã ghi");
        for file in files {
            self.print(&format!("  {}", file.display()));
        }
    }

    fn failures(&self, results: &Results) {
        if results.failures.is_empty() {
            return;
        }
        self.print("");
        self.print(&self.style.paint(Tone::Bad, "Chỗ hỏng"));
        for (index, failure) in results.failures.iter().enumerate() {
            let mut title = format!("{}. {}", index + 1, self.name(&failure.place));
            if results.stats.iterations.total > 1 {
                title += &format!("{}vòng {}", self.dot(), failure.iteration + 1);
            }
            self.print(&indented(2, &title));
            self.print(&indented(5, &self.name(&failure.what)));
            let detail = self.style.paint(Tone::Dim, &self.safe(&failure.detail));
            self.print(&indented(5, &detail));
        }
    }
}

impl Listener for Terminal {
    fn on(&self, event: &Event) {
        match event {
            Event::RunStarted {
                collection,
                iterations,
                requests,
            } => self.started(collection, *iterations, *requests),
            Event::IterationStarted { .. } | Event::IterationFinished { .. } => {}
            Event::ItemStarted {
                item,
                iteration,
                attempt,
            } => {
                if *attempt > 1 {
                    let text = format!("{} thử lại, lần {attempt}", self.style.mark(Mark::Retry));
                    return self.line(Tone::Warn, &text);
                }
                let mark = self.style.mark(Mark::Item);
                let mut title = format!("{mark} {}", self.name(&place(item)));
                if *iteration > 0 {
                    title += &format!("{}vòng {}", self.dot(), iteration + 1);
                }
                self.print("");
                self.print(&self.style.paint(Tone::Strong, &title));
            }
            Event::Console { level, values, .. } => self.console(*level, &console_text(values)),
            Event::Warning { text, .. } => self.warning(text),
            Event::Traffic { source, result, .. } => self.traffic(*source, result, false),
            Event::Test { result, .. } => self.test(result),
            Event::ItemRetried(report) | Event::ItemFinished(report) => self.finished(report),
        }
    }
}

/// Thụt cả các dòng sau, để chữ nhiều dòng vẫn thẳng cột.
fn indented(width: usize, text: &str) -> String {
    let margin = " ".repeat(width);
    let lines = text.lines().map(|line| format!("{margin}{line}"));
    lines.collect::<Vec<_>>().join("\n")
}

fn shorten(text: &str) -> String {
    if text.len() <= LONGEST_BODY {
        return text.to_owned();
    }
    let mut end = LONGEST_BODY;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let rest = (text.len() - end) as u64;
    format!("{}\n… còn {} nữa", &text[..end], size(rest))
}

/// Body để in: chữ thì giữ nguyên, dữ liệu nhị phân thì chỉ báo kích thước.
fn body_text(body: &[u8], content_type: Option<&str>) -> String {
    match decode(body, content_type) {
        Some(text) => text.into_owned(),
        None => format!("(dữ liệu nhị phân, {})", size(body.len() as u64)),
    }
}

/// Body của request để in. File chỉ in tên, vì có thể rất lớn.
pub fn sent_text(body: &Body) -> String {
    let part = |part: &Part| match part {
        Part::Bytes(bytes) => body_text(bytes, None),
        Part::File { path, len } => format!("(file {}, {})", path.display(), size(*len)),
    };
    body.parts().iter().map(part).collect()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use s1post_runner::{Listener, Redactor};

    use super::*;
    use crate::{
        ledger::Ledger,
        sample::{self, Shared},
    };

    /// Chữ in ra khi chạy bộ sự kiện mẫu.
    fn printed(verbose: bool) -> String {
        let shared = Shared::default();
        let masks = Masks::new(Redactor::new());
        masks.learn(&sample::scopes());
        let terminal = Terminal::new(
            Box::new(shared.clone()),
            Style {
                color: false,
                unicode: true,
            },
            verbose,
            masks,
        );
        let ledger = Ledger::new(false);
        for event in sample::events() {
            terminal.on(&event);
            ledger.on(&event);
        }
        let end = Some(RunEnd::Completed);
        terminal.summary(&ledger.take(), end, Duration::from_millis(150));
        shared.text()
    }

    #[test]
    fn a_run_reads_from_top_to_bottom() {
        assert_eq!(
            printed(false),
            r#"Cửa hàng · 4 request

▸ Đăng nhập
  ! biến chưa khai báo: page
  log token là {"t":"****"} 1
  POST http://shop.test/login · 200 OK · 22 ms · 33 B
  ✓ có token

▸ Đơn hàng / Xem đơn
  GET http://shop.test/a?x=1 · 302 Found · 10 ms · 0 B
  ↳ GET http://shop.test/b · 404 Not Found · 12 ms · 15 B
  ↳ script gửi GET http://shop.test/log · 200 OK · 7 ms · 2 B
  ✗ trả về <200>
    AssertionError: expected 404 to equal 200
    at Đơn hàng/test:3:5
  ○ có đơn (bỏ qua)
  ! Script test của "Đơn hàng" lỗi
    TypeError: x is not a function
    at Đơn hàng/test:3:5

▸ Đơn hàng / Xóa đơn
  DELETE http://shop.test/a · 5 ms
  ✗ Không nhận được câu trả lời: server đóng kết nối trước khi trả lời xong

▸ Dọn
  ○ script bỏ qua request này

HỎNG · 1 vòng · 150 ms
  Request  4, hỏng 1, bỏ qua 1
  Test     2, hỏng 1, bỏ qua 1
  Script   lỗi 1
  Trả lời  trung bình 22 ms, nhanh nhất 22 ms, chậm nhất 22 ms, nhận 290 B

Chỗ hỏng
  1. Đơn hàng / Xem đơn
     trả về <200>
     AssertionError: expected 404 to equal 200
  2. Đơn hàng / Xem đơn
     Script test của "Đơn hàng" lỗi
     TypeError: x is not a function
  3. Đơn hàng / Xóa đơn
     Không nhận được câu trả lời
     server đóng kết nối trước khi trả lời xong
"#
        );
    }

    #[test]
    fn verbose_shows_the_messages_without_secrets() {
        let text = printed(true);
        assert!(
            text.contains(
                r#"  > POST /login HTTP/1.1
  > Host: shop.test
  > Content-Type: application/json
  > Authorization: Bearer ****
  >
  > {"key":"****"}
  < HTTP/1.1 200 OK
  < Content-Type: application/json
  < Set-Cookie: ****
  <
  < {"token":"****","n":1.0}
  DNS 1 ms · kết nối 2 ms · gửi 1 ms · chờ 17 ms · tải 1 ms
"#
            ),
            "{text}"
        );
        assert!(!text.contains(sample::SECRET));
    }

    #[test]
    fn a_preview_shows_what_would_be_sent() {
        let shared = Shared::default();
        let style = Style {
            color: false,
            unicode: true,
        };
        let terminal = Terminal::new(
            Box::new(shared.clone()),
            style,
            false,
            Masks::new(Redactor::new()),
        );
        let item = sample::info("i", &[], "Thử");
        let outcome = ItemOutcome::Preview(Box::new(sample::preview()));
        let report = sample::report(&item, 0, serde_json::Value::Null, outcome);
        terminal.on(&Event::ItemFinished(Arc::new(report)));
        assert_eq!(
            shared.text(),
            r#"  Chưa gửi, chỉ xem trước:
  > POST /a?x=1 HTTP/1.1
  > Host: shop.test
  > Content-Type: application/json
  >
  > {"a":1}
"#
        );
    }

    #[test]
    fn long_and_binary_bodies_do_not_flood_the_screen() {
        assert_eq!(shorten("ngắn"), "ngắn");
        let long = shorten(&"ă".repeat(LONGEST_BODY));
        assert_eq!(long.lines().last(), Some("… còn 20 KB nữa"));
        assert_eq!(long.lines().map(str::len).max(), Some(LONGEST_BODY));
        assert_eq!(body_text(b"\x89PNG\0", None), "(dữ liệu nhị phân, 5 B)");
    }
}
