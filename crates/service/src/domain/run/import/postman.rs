//! The results file Postman's Collection Runner exports. It has only status, time and test names.

use serde_json::Value;

use super::{Items, newman::row, past_entry, text};
use crate::domain::{
    request::report::{
        HopView, ResponseView, ScriptPhase, SendReport, SendState, TestState, TestView, TimingsView,
    },
    run::{
        export::{Kept, Whole},
        result::{Detail, RunItemInfo, RunSetup, RunSource},
    },
};

pub(super) fn read(file: &Value) -> Whole {
    let name = text(&file["name"]);
    let mut items = Items::default();
    let mut rounds: Vec<Vec<Kept>> = vec![];
    for one in file["results"].as_array().into_iter().flatten() {
        let id = text(&one["id"]);
        let own = text(&one["name"]);
        let key = if id.is_empty() {
            own.clone()
        } else {
            id.clone()
        };
        let item = items.place(key, || RunItemInfo {
            id: Some(id).filter(|id| !id.is_empty()),
            name: own,
            method: text(&one["method"]),
            path: vec![name.clone()],
        });
        let last = std::slice::from_ref(&one["tests"]);
        let tests = one["allTests"].as_array().map_or(last, Vec::as_slice);
        for (iteration, tests) in tests.iter().enumerate() {
            let report = report(one, iteration, tests);
            let kept = Kept {
                row: row(&report, item, iteration as u32),
                detail: Detail {
                    // Postman writes no bodies in this file.
                    body_dropped: true,
                    report,
                    ..Detail::default()
                },
                ..Kept::default()
            };
            if rounds.len() <= iteration {
                rounds.resize_with(iteration + 1, Vec::new);
            }
            rounds[iteration].push(kept);
        }
    }
    let at = started(&file["timestamp"]);
    let elapsed = file["totalTime"].as_f64().unwrap_or_default();
    Whole {
        entry: past_entry(&name, at, elapsed, RunSource::Postman),
        setup: RunSetup {
            iterations: rounds.len().max(1) as u32,
            ..RunSetup::default()
        },
        items: items.list,
        results: rounds.into_iter().flatten().collect(),
        ..Whole::default()
    }
}

fn report(one: &Value, iteration: usize, tests: &Value) -> SendReport {
    let time = one["times"][iteration].as_f64();
    // Multi-iteration exports write times as text.
    let time = time.or_else(|| one["times"][iteration].as_str()?.parse().ok());
    let elapsed = time.or(one["time"].as_f64()).unwrap_or_default();
    let status = one["responseCode"]["code"].as_u64().unwrap_or_default() as u16;
    let tests = tests.as_object().into_iter().flatten();
    SendReport {
        state: match status {
            0 => SendState::Failed,
            _ => SendState::Answered,
        },
        response: (status > 0).then(|| ResponseView {
            status,
            reason: text(&one["responseCode"]["name"]),
            ..ResponseView::default()
        }),
        hops: vec![HopView {
            method: text(&one["method"]),
            url: text(&one["url"]),
            timings: TimingsView {
                wait: elapsed,
                total: elapsed,
                ..TimingsView::default()
            },
            ..HopView::default()
        }],
        tests: tests
            .map(|(name, passed)| TestView {
                name: name.clone(),
                state: match passed.as_bool() {
                    Some(true) => TestState::Passed,
                    _ => TestState::Failed,
                },
                phase: ScriptPhase::AfterResponse,
                ..TestView::default()
            })
            .collect(),
        elapsed,
        ..SendReport::default()
    }
}

/// `2024-05-06T07:08:09.123Z` to Unix milliseconds. 0 when unreadable.
fn started(at: &Value) -> i64 {
    let read = || {
        let (date, time) = at.as_str()?.trim_end_matches('Z').split_once('T')?;
        let mut date = date.splitn(3, '-').map(str::parse::<i64>);
        let (year, month, day) = (date.next()?.ok()?, date.next()?.ok()?, date.next()?.ok()?);
        let mut time = time.splitn(3, ':');
        let hour: i64 = time.next()?.parse().ok()?;
        let minute: i64 = time.next()?.parse().ok()?;
        let second: f64 = time.next()?.parse().ok()?;
        // Counts days in the Gregorian calendar, treating March as the first month so the leap day
        // falls at the end.
        let (year, month) = if month > 2 {
            (year, month - 3)
        } else {
            (year - 1, month + 9)
        };
        let days = 365 * year + year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400);
        let days = days + (153 * month + 2) / 5 + day - 1 - 719_468;
        let minutes = (days * 24 + hour) * 60 + minute;
        Some(minutes * 60_000 + (second * 1000.0) as i64)
    };
    read().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_start_is_read_from_the_iso_form() {
        for (text, expected) in [
            ("2025-01-02T03:04:05.678Z", 1_735_787_045_678),
            ("1970-01-01T00:00:00.000Z", 0),
            ("2024-02-29T00:00:00.000Z", 1_709_164_800_000),
            ("hôm qua", 0),
        ] {
            assert_eq!(started(&json!(text)), expected, "{text}");
        }
    }
}
