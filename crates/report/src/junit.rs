//! JUnit XML file for Jenkins, GitLab and other CI tools.

use std::{fmt::Write, time::Duration};

/// Name of the test case that stands for sending the request itself.
pub const SEND: &str = "Send request";

/// One request in one iteration.
pub struct Suite {
    pub name: String,
    /// CI tools match a test across runs by this name together with the test name.
    pub class: String,
    pub timestamp: String,
    /// Seconds.
    pub time: f64,
    pub cases: Vec<Case>,
    pub warnings: Vec<String>,
}

pub struct Case {
    pub name: String,
    pub problem: Option<Problem>,
}

pub struct Problem {
    /// `failure` is an assertion that did not hold, `error` is one that could not be checked.
    pub tag: &'static str,
    pub kind: String,
    pub message: String,
    pub detail: String,
}

impl Problem {
    pub fn skipped() -> Self {
        Self {
            tag: "skipped",
            kind: String::new(),
            message: String::new(),
            detail: String::new(),
        }
    }
}

pub fn write(suites: &[Suite], elapsed: Duration) -> String {
    let sum = |count: fn(&Suite) -> usize| suites.iter().map(count).sum::<usize>();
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

impl Suite {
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
            // The time belongs to the whole request, so it is written once. CI tools would otherwise add it up.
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

/// XML 1.0 forbids most control characters, even when encoded.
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
    use super::*;

    #[test]
    fn characters_that_break_xml_are_replaced() {
        assert_eq!(
            escape("a\u{0}\u{b}\u{ffff}<&>\"'\n"),
            "a\u{fffd}\u{fffd}\u{fffd}&lt;&amp;&gt;&quot;'&#10;"
        );
    }
}
