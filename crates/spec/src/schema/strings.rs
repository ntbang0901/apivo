//! Sample strings and numbers from `format`, `pattern` and limits.

use serde_json::Value as Json;

use super::{Schemas, Shape};
use crate::read::{Node, json_number};

/// Above this `minLength` the sample text would only make the request hard to read.
const LONGEST: usize = 10_000;

/// Sample values for common `format`s. A non-zero `turn` gives a different value, so array items do not repeat.
fn by_format(format: &str, turn: usize) -> Option<String> {
    let day = turn % 28 + 1;
    let number = turn % 250 + 1;
    Some(match format {
        "date-time" | "datetime" | "iso8601" | "timestamp" => format!("2026-01-{day:02}T09:30:00Z"),
        // Two date types specific to RAML.
        "datetime-only" => format!("2026-01-{day:02}T09:30:00"),
        "time-only" => format!("09:30:{:02}", turn % 60),
        // The date type of RAML 0.8 and of HTTP headers. 1 January 2026 is a Thursday.
        "http-date" => {
            let week = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
            format!("{}, {day:02} Jan 2026 09:30:00 GMT", week[(day - 1) % 7])
        }
        "date" => format!("2026-01-{day:02}"),
        "time" => format!("09:30:{:02}Z", turn % 60),
        "duration" => format!("P{number}D"),
        "email" | "idn-email" => match turn {
            0 => "user@example.com".into(),
            turn => format!("user{turn}@example.com"),
        },
        "hostname" | "idn-hostname" => match turn {
            0 => "example.com".into(),
            turn => format!("host{turn}.example.com"),
        },
        "ipv4" | "ip" => format!("192.0.2.{number}"),
        "ipv6" => format!("2001:db8::{number:x}"),
        "uri" | "url" | "iri" => match turn {
            0 => "https://example.com".into(),
            turn => format!("https://example.com/{turn}"),
        },
        "uri-reference" | "iri-reference" => format!("/{number}"),
        "json-pointer" => format!("/{turn}"),
        "uuid" | "guid" => format!("123e4567-e89b-42d3-a456-4266141740{:02x}", turn % 256),
        "byte" | "base64" => match turn {
            0 => "c3RyaW5n".into(),
            turn => format!("c3RyaW5n{:04}", turn % 10_000),
        },
        "phone" | "phone-number" | "e164" => format!("+8490000{:04}", turn % 10_000),
        _ => return None,
    })
}

/// A limit like `1e40` is pulled back to where addition does not overflow.
fn whole_number(node: &Node, round: fn(f64) -> f64) -> Option<i128> {
    const MOST: i128 = 10_i128.pow(30);
    let text = node.plain()?;
    let exact = text.parse::<i128>().ok();
    let number = exact.or_else(|| Some(round(text.parse().ok()?) as i128))?;
    Some(number.clamp(-MOST, MOST))
}

impl<'a> Schemas<'a> {
    pub(super) fn sample_string(&self, shape: &Shape<'a>, turn: usize) -> String {
        let least = shape.all("minLength").filter_map(count).max().unwrap_or(0);
        let most = shape.all("maxLength").filter_map(count).min();
        let most = most.unwrap_or(usize::MAX);
        let fits = |text: &str| (least..=most).contains(&text.chars().count());
        let format = shape.all("format").find_map(Node::text);
        let named = format.and_then(|format| by_format(format, turn));
        let named = named.filter(|text| fits(text));

        let patterns: Vec<_> = shape
            .all("pattern")
            .filter_map(Node::text)
            .filter_map(|text| self.pattern(text))
            .collect();
        let matches = |text: &str| patterns.iter().all(|one| one.matches(text));
        if let Some(text) = named.filter(|text| matches(text)) {
            return text;
        }
        let length = least.min(LONGEST);
        let made = patterns
            .iter()
            .filter_map(|pattern| pattern.example(length, most, turn));
        let text = made
            .into_iter()
            .find(|text| matches(text))
            .unwrap_or_else(|| match turn {
                0 => "string".into(),
                turn => format!("string{turn}"),
            });
        if fits(&text) || !patterns.is_empty() {
            return text;
        }
        let mut letters = text.chars().rev().cycle();
        let size = text.chars().count().clamp(length, most.max(length));
        // Cut at the start so the numeric part still tells the values apart.
        let mut cut: Vec<char> = letters.by_ref().take(size).collect();
        cut.reverse();
        cut.into_iter().collect()
    }

    pub(super) fn sample_integer(shape: &Shape<'a>, turn: usize) -> Json {
        let whole = |node: &Node| whole_number(node, f64::ceil);
        let floor = |node: &Node| whole_number(node, f64::floor);
        let mut least: Option<i128> = None;
        let mut most: Option<i128> = None;
        for part in &shape.parts {
            let step = |key| i128::from(part.is_on(key));
            let low = part.get("minimum").and_then(whole);
            let low = low.map(|low| low + step("exclusiveMinimum"));
            let open = part.get("exclusiveMinimum").and_then(floor);
            least = least.max(low).max(open.map(|low| low + 1));
            let high = part.get("maximum").and_then(floor);
            let high = high.map(|high| high - step("exclusiveMaximum"));
            let open = part.get("exclusiveMaximum").and_then(whole);
            for high in [high, open.map(|high| high - 1)].into_iter().flatten() {
                most = Some(most.map_or(high, |most| most.min(high)));
            }
        }
        let step = shape.all("multipleOf").find_map(whole).unwrap_or(1).max(1);
        let turn = turn as i128;
        let start = match (least, most) {
            (Some(least), _) if least > 1 => least,
            (_, Some(most)) if most < 1 => least.unwrap_or(most),
            _ => 1,
        };
        let mut value = start.div_euclid(step) * step;
        if value < start {
            value += step;
        }
        value += turn * step;
        if let Some(most) = most.filter(|most| value > *most) {
            let last = most.div_euclid(step) * step;
            value = last - turn * step;
        }
        json_number(&value.to_string())
    }

    pub(super) fn sample_number(shape: &Shape<'a>, turn: usize) -> Json {
        let number = |node: &Node| node.plain()?.parse::<f64>().ok();
        let least = shape.all("minimum").filter_map(number);
        let least = least.chain(shape.all("exclusiveMinimum").filter_map(number));
        let least = least.fold(f64::NEG_INFINITY, f64::max);
        let most = shape.all("maximum").filter_map(number);
        let most = most.chain(shape.all("exclusiveMaximum").filter_map(number));
        let most = most.fold(f64::INFINITY, f64::min);
        let step = shape
            .all("multipleOf")
            .filter_map(number)
            .find(|step| *step > 0.0);
        if let Some(step) = step {
            let first = if least > 1.0 {
                least
            } else {
                1.0_f64.min(most)
            };
            let times = (first / step).ceil() + turn as f64;
            let times = if times * step > most {
                (most / step).floor() - turn as f64
            } else {
                times
            };
            // `3 * 0.1` gives 0.30000000000000004, so round to the digits of the step.
            let digits = step
                .to_string()
                .split_once('.')
                .map_or(0, |(_, rest)| rest.len());
            return json_number(&format!("{:.digits$}", times * step));
        }
        let turn = turn as f64;
        let is_inside = |value: f64| value > least && value < most;
        let candidates = [
            1.5 + turn,
            0.5 / (turn + 1.0),
            least + 1.0 + turn,
            most - 1.0 - turn,
        ];
        let value = candidates.into_iter().find(|value| is_inside(*value));
        let value = value.unwrap_or_else(|| match (least + most) / 2.0 {
            middle if middle.is_finite() => middle,
            _ if least.is_finite() => least,
            _ => most,
        });
        serde_json::Number::from_f64(value).map_or(Json::Null, Json::Number)
    }
}

fn count(node: &Node) -> Option<usize> {
    let number: f64 = node.plain()?.parse().ok()?;
    (number >= 0.0).then_some(number as usize)
}
