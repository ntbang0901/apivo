//! Prints the progress and results of a run to the terminal.

mod summary;

use std::{
    io::Write,
    sync::{Mutex, PoisonError},
    time::SystemTime,
};

use s1post_core::{Exchange, Headers, Hop, Response, Timings, plural};
use s1post_runner::{
    Delivery, Event, ItemOutcome, ItemReport, Listener, Source, hops, status_text,
};
use s1post_script::{LogLevel, ScriptError, TestResult, TestStatus};

use time::UtcOffset;

use super::record::level_name;
use crate::{
    body::{body_text, sent_text},
    broken::{how_it_failed, how_sending_failed},
    clock,
    ledger::{console_text, phase_name, place},
    masks::Masks,
    text::{Mark, Style, Tone, clean, size, time},
};

/// Longer bodies are cut when printed with --verbose.
const LONGEST_BODY: usize = 20_000;

/// Parts the user wants removed or added with the `--reporter-cli-*` flags.
#[derive(Clone, Copy, Debug, Default)]
pub struct Trim {
    pub no_banner: bool,
    pub no_console: bool,
    pub no_tests: bool,
    pub no_passed_tests: bool,
    pub no_summary: bool,
    pub no_failures: bool,
    /// Print the local time before each exchange.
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

    /// No error once the terminal is closed, for example when the user pipes into `head`.
    pub fn print(&self, text: &str) {
        let mut out = self.out.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = writeln!(out, "{text}");
    }

    /// Masks secrets and removes control characters. All text this program did not write goes through here.
    fn safe(&self, text: &str) -> String {
        clean(&self.masks.text(text)).into_owned()
    }

    /// A name has to stay on one line, or what follows looks like another result line.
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
            plural(requests, "request"),
        ];
        if iterations > 1 {
            parts.push(plural(iterations, "iteration"));
        }
        self.print(&parts.join(&self.dot()));
    }

    /// `answer_elsewhere` drops the body of the last response, because it is printed elsewhere.
    pub fn traffic(&self, source: Source, result: &Delivery, answer_elsewhere: bool) {
        let hops = hops(result);
        let last = hops.len().saturating_sub(1);
        for (index, hop) in hops.into_iter().enumerate() {
            let label = match source {
                Source::Request if index == 0 => String::new(),
                Source::Request => self.sub(""),
                Source::Login => self.sub("login "),
                Source::Script => self.sub("sent by script "),
                Source::Nested => self.sub("runRequest "),
                Source::Token => self.sub("token request "),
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
            parts.push(self.status(response));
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

    /// The status line of the response, with the final URL when it was redirected.
    pub fn status_line(&self, exchange: &Exchange) {
        if exchange.hops().count() > 1 {
            let url = self.url(&exchange.last().request.url.to_string());
            let text = format!("{} redirected to {url}", self.style.mark(Mark::Sub));
            self.print(&self.style.paint(Tone::Dim, &text));
        }
        let response = exchange.response();
        let status = self.status(response);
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

    fn status(&self, response: &Response) -> String {
        let status = response.status;
        let reason = self.safe(status_text(response));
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
            // Mask before cutting, or the first half of a secret at the cut would leak.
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
            ("connect", timings.tcp),
            ("TLS", timings.tls),
            ("send", Some(timings.send)),
            ("wait", Some(timings.wait)),
            ("download", Some(timings.download)),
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
                let text = format!("{} {name} (skipped)", self.style.mark(Mark::Skip));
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
        let name = level_name(level);
        let tone = match level {
            LogLevel::Log | LogLevel::Debug => Tone::Dim,
            LogLevel::Info => Tone::Key,
            LogLevel::Warn => Tone::Warn,
            LogLevel::Error => Tone::Bad,
        };
        let text = clean(&self.masks.body(text)).into_owned();
        self.print(&indented(
            2,
            &format!("{} {text}", self.style.paint(tone, name)),
        ));
    }

    /// A request sent along because the running one needs its response.
    pub fn along(&self, name: &str) {
        self.line(Tone::Dim, &format!("  Also sending {}", self.safe(name)));
    }

    pub fn warning(&self, text: &str) {
        self.line(Tone::Warn, &format!("! {}", self.safe(text)));
    }

    pub fn finished(&self, report: &ItemReport) {
        match &report.outcome {
            ItemOutcome::Skipped => {
                let text = format!("{} skipped by a script", self.style.mark(Mark::Skip));
                self.line(Tone::Dim, &text);
            }
            ItemOutcome::Preview { request, .. } => {
                self.line(Tone::Strong, "Not sent, preview only:");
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
            self.line(
                Tone::Bad,
                &format!("! {phase} script of \"{owner}\" failed"),
            );
            self.script_error(&problem.error);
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
                    let text = format!("{} retry, attempt {attempt}", self.style.mark(Mark::Retry));
                    return self.line(Tone::Warn, &text);
                }
                let mark = self.style.mark(Mark::Item);
                let mut title = format!("{mark} {}", self.name(&place(item)));
                if *iteration > 0 {
                    title += &format!("{}iteration {}", self.dot(), iteration + 1);
                }
                self.print("");
                self.print(&self.style.paint(Tone::Strong, &title));
            }
            Event::Console { level, values, .. } => self.console(*level, &console_text(values)),
            Event::Warning { text, .. } => self.warning(text),
            Event::Query { query, .. } => {
                let level = match query.error {
                    Some(_) => LogLevel::Error,
                    None => LogLevel::Info,
                };
                self.console(level, &query.to_string());
            }
            Event::Traffic { source, result, .. } => self.traffic(*source, result, false),
            Event::Test { result, .. } => self.test(result),
            Event::ItemRetried(report) | Event::ItemFinished(report) => self.finished(report),
        }
    }
}

/// Indents the following lines too, so multi-line text stays aligned.
fn indented(width: usize, text: &str) -> String {
    let margin = " ".repeat(width);
    let lines = text.lines().map(|line| format!("{margin}{line}"));
    lines.collect::<Vec<_>>().join("\n")
}

fn shorten(text: &str) -> String {
    if text.len() <= LONGEST_BODY {
        return text.to_owned();
    }
    let end = text.floor_char_boundary(LONGEST_BODY);
    let rest = (text.len() - end) as u64;
    format!("{}\n… {} more", &text[..end], size(rest))
}

#[cfg(test)]
mod tests {
    use std::{sync::Arc, time::Duration};

    use s1post_runner::{Listener, Redactor, RunEnd};

    use super::*;
    use crate::{
        ledger::Ledger,
        sample::{self, Shared},
    };

    /// What printing the sample events produces.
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
            r#"Shop · 4 requests

▸ Sign in
  ! undeclared variables: page
  log token is {"t":"****"} 1
  POST http://shop.test/login · 200 OK · 22 ms · 33 B
  ✓ has a token

▸ Orders / Get order
  GET http://shop.test/a?x=1 · 302 Found · 10 ms · 0 B
  ↳ GET http://shop.test/b · 404 Not Found · 12 ms · 11 B
  ↳ sent by script GET http://shop.test/log · 200 OK · 7 ms · 2 B
  ✗ returns <200>
    AssertionError: expected 404 to equal 200
    at Orders/test:3:5
  ○ has an order (skipped)
  ! Test script of "Orders" failed
    TypeError: x is not a function
    at Orders/test:3:5

▸ Orders / Delete order
  DELETE http://shop.test/a · 5 ms
  ✗ No response: the server closed the connection before the response was complete

▸ Cleanup
  ○ skipped by a script

FAILED · 1 iteration · 150 ms
  Requests  4, 1 failed, 1 skipped
  Tests     2, 1 failed, 1 skipped
  Scripts   1 error
  Timing    average 22 ms, fastest 22 ms, slowest 22 ms, received 286 B

Failures
  1. Orders / Get order
     returns <200>
     AssertionError: expected 404 to equal 200
  2. Orders / Get order
     Test script of "Orders" failed
     TypeError: x is not a function
  3. Orders / Delete order
     No response
     the server closed the connection before the response was complete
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
  DNS 1 ms · connect 2 ms · send 1 ms · wait 17 ms · download 1 ms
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
        let item = sample::info("i", &[], "Try");
        let report = sample::report(&item, 0, serde_json::Value::Null, sample::preview());
        terminal.on(&Event::ItemFinished(Arc::new(report)));
        assert_eq!(
            shared.text(),
            r#"  Not sent, preview only:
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
        assert_eq!(long.lines().last(), Some("… 20 KB more"));
        assert_eq!(long.lines().map(str::len).max(), Some(LONGEST_BODY));
    }
}
