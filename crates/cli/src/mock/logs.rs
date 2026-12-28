//! `s1post mock log`: reads the log written by the app and the command line.

use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet},
    sync::Arc,
    time::Duration,
};

use anyhow::{Result, bail};
use s1post_local::{DATABASE, Db, FileKey, MockCallFilter, now};
use serde_json::Value;
use time::{
    Date, OffsetDateTime, PrimitiveDateTime, UtcOffset, format_description::well_known::Rfc3339,
    macros::format_description,
};

use super::{
    find,
    manage::{here, report},
    say,
};
use crate::{args::MockLogArgs, interrupt::Interrupts, machine, serving::known_space};

/// Path filtering happens after reading, so read everything each run still keeps.
const EVERYTHING: u32 = s1post_local::KEPT_CALLS as u32;
const AGAIN: Duration = Duration::from_millis(500);
/// Lines are written by several threads, so following re-reads this many milliseconds before the newest line.
const LATE: i64 = 2_000;

/// `30s`, `5m`, `2h`, `7d` count back from now; otherwise an ISO time. Returns milliseconds since 1970.
fn moment(text: &str, offset: UtcOffset) -> Result<i64> {
    let millis = |at: OffsetDateTime| i64::try_from(at.unix_timestamp_nanos() / 1_000_000);
    let unit = match text.chars().last() {
        Some('s') => Some(1),
        Some('m') => Some(60),
        Some('h') => Some(3_600),
        Some('d') => Some(86_400),
        _ => None,
    };
    if let Some(unit) = unit
        && let Ok(number) = text[..text.len() - 1].parse::<i64>()
        && number >= 0
    {
        return Ok(now().saturating_sub(number.saturating_mul(unit * 1_000)));
    }
    if let Ok(at) = OffsetDateTime::parse(text, &Rfc3339) {
        return Ok(millis(at)?);
    }
    let typed = text.replace('T', " ");
    let minutes = format_description!("[year]-[month]-[day] [hour]:[minute]");
    let seconds = format_description!("[year]-[month]-[day] [hour]:[minute]:[second]");
    let day = format_description!("[year]-[month]-[day]");
    let local = PrimitiveDateTime::parse(&typed, seconds)
        .or_else(|_| PrimitiveDateTime::parse(&typed, minutes))
        .or_else(|_| Date::parse(&typed, day).map(Date::midnight));
    let Ok(local) = local else {
        bail!("cannot read the time \"{text}\", use 30s, 5m, 2h, 7d or an ISO time");
    };
    Ok(millis(local.assume_offset(offset))?)
}

fn statuses(text: &str) -> Result<(u16, u16)> {
    if let Some(class) = text.to_ascii_lowercase().strip_suffix("xx")
        && let Ok(class @ 1..=5) = class.parse::<u16>()
    {
        return Ok((class * 100, class * 100 + 99));
    }
    match text.parse::<u16>() {
        Ok(status) => Ok((status, status)),
        Err(_) => bail!("--status takes a code such as 404, or a class such as 5xx"),
    }
}

/// `*` is any string, `?` one character. Case-insensitive, matched against the whole path.
fn matches(pattern: &str, path: &str) -> bool {
    let pattern: Vec<char> = pattern.to_lowercase().chars().collect();
    let path: Vec<char> = path.to_lowercase().chars().collect();
    let (mut p, mut t) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while t < path.len() {
        match pattern.get(p) {
            Some('*') => {
                star = Some((p, t));
                p += 1;
            }
            Some(&wanted) if wanted == '?' || wanted == path[t] => {
                p += 1;
                t += 1;
            }
            _ => {
                let Some((at, from)) = star else { return false };
                star = Some((at, from + 1));
                p = at + 1;
                t = from + 1;
            }
        }
    }
    pattern[p..].iter().all(|one| *one == '*')
}

struct Line {
    at: i64,
    run: i64,
    seq: u64,
    mock: String,
    row: Value,
}

/// A call's `at` is taken when it finishes, later than lines its code logs midway. Within one run `seq`
/// gives the right order; the time only interleaves different runs.
fn newest_first(lines: &mut [Line]) {
    lines.sort_by_key(|one| Reverse((one.run, one.seq)));
    let mut run = None;
    let mut floor = i64::MAX;
    let mut keys = HashMap::new();
    for line in lines.iter() {
        if run != Some(line.run) {
            (run, floor) = (Some(line.run), i64::MAX);
        }
        floor = floor.min(line.at);
        keys.insert((line.run, line.seq), floor);
    }
    lines.sort_by_key(|one| {
        let at = keys.get(&(one.run, one.seq)).copied().unwrap_or(one.at);
        Reverse((at, one.run, one.seq))
    });
}

struct Wanted {
    space: String,
    mock: Option<String>,
    filter: MockCallFilter,
    path: Option<String>,
    limit: u32,
}

impl Wanted {
    /// Newest first.
    fn read(&self, db: &Db) -> Result<Vec<Line>> {
        let mut lines = vec![];
        for run in db.mock_runs(&self.space, self.mock.as_deref())? {
            let most = if self.path.is_some() {
                EVERYTHING
            } else {
                self.limit
            };
            let calls = db.mock_calls(run.id, &self.filter, most)?;
            let kept = calls.into_iter().filter(|call| {
                self.path
                    .as_deref()
                    .is_none_or(|pattern| matches(pattern, &call.path))
            });
            for call in kept.take(self.limit as usize) {
                let mut row: Value = serde_json::from_str(&call.row).unwrap_or_default();
                if let Some(object) = row.as_object_mut() {
                    object.remove("detail");
                    object.insert("run".into(), run.id.into());
                    object.insert("mock".into(), run.name.clone().into());
                }
                lines.push(Line {
                    at: call.at,
                    run: run.id,
                    seq: call.seq,
                    mock: run.name.clone(),
                    row,
                });
            }
        }
        newest_first(&mut lines);
        lines.truncate(self.limit as usize);
        Ok(lines)
    }
}

fn print(line: &Line, is_json: bool, offset: UtcOffset) {
    if is_json {
        say(&line.row.to_string());
        return;
    }
    let at = OffsetDateTime::from_unix_timestamp_nanos(i128::from(line.at) * 1_000_000);
    let at = at.map_or_else(
        |_| String::new(),
        |at| {
            let at = at.to_offset(offset);
            format!(
                "{:02}-{:02} {:02}:{:02}:{:02}",
                u8::from(at.month()),
                at.day(),
                at.hour(),
                at.minute(),
                at.second()
            )
        },
    );
    let text = |key: &str| line.row[key].as_str().unwrap_or_default();
    let mock = &line.mock;
    let rest = if matches!(text("kind"), "script" | "state") {
        let words = [text("method"), text("path"), text("note")];
        let words: Vec<&str> = words.into_iter().filter(|word| !word.is_empty()).collect();
        words.join(" ")
    } else {
        let status = match line.row["status"].as_u64() {
            Some(0) | None => "no response".to_owned(),
            Some(status) => status.to_string(),
        };
        let used = line.row["example"]["name"].as_str();
        let used = used.map_or_else(|| text("note").to_owned(), |name| format!("«{name}»"));
        let elapsed = line.row["elapsedMs"].as_u64().unwrap_or_default();
        format!(
            "{} {} {status} {used} {elapsed} ms",
            text("method"),
            text("path")
        )
    };
    say(&format!("{at}  {mock}  {rest}"));
}

async fn work(args: &MockLogArgs, offset: UtcOffset) -> Result<()> {
    let filter = MockCallFilter {
        method: args.method.clone().unwrap_or_default(),
        status: args.status.as_deref().map(statuses).transpose()?,
        since: args
            .since
            .as_deref()
            .map(|text| moment(text, offset))
            .transpose()?,
        until: args
            .until
            .as_deref()
            .map(|text| moment(text, offset))
            .transpose()?,
        ..MockCallFilter::default()
    };
    let space = here()?;
    let mock = args
        .mock
        .as_deref()
        .map(|one| find(&space, one))
        .transpose()?;
    let data = machine::data_dir()?;
    let db = data.join(DATABASE);
    let known = if db.is_file() {
        let db = Db::open_read_only(&db, Arc::new(FileKey(data.join("key"))))?;
        known_space(&db, space.root(), &space.manifest().id).map(|known| (db, known))
    } else {
        None
    };
    let Some((db, known)) = known else {
        eprintln!("No log yet: the app has not opened this workspace on this machine.");
        return Ok(());
    };
    let mut wanted = Wanted {
        space: known.id,
        mock,
        filter,
        path: args.path.clone(),
        limit: args.limit,
    };
    let mut lines = wanted.read(&db)?;
    if !args.follow {
        for line in &lines {
            print(line, args.json, offset);
        }
        return Ok(());
    }
    // Following appends new lines below, so the first part also prints in time order.
    lines.reverse();
    let mut interrupts = Interrupts::listen()?;
    let mut seen = HashSet::new();
    // Do not look back past the first printed line, or lines beyond `--limit` show up as new.
    let asked = wanted.filter.since;
    let first = lines.iter().map(|one| one.at).min();
    let mut newest = None;
    loop {
        for line in &lines {
            if seen.insert((line.run, line.seq)) {
                print(line, args.json, offset);
                newest = newest.max(Some(line.at));
            }
        }
        let recent = newest.map(|at: i64| (at - LATE).max(first.unwrap_or(i64::MIN)));
        wanted.filter.since = asked.max(recent);
        tokio::select! {
            () = tokio::time::sleep(AGAIN) => {}
            _ = interrupts.next() => return Ok(()),
        }
        wanted.limit = EVERYTHING;
        lines = wanted.read(&db)?;
        lines.reverse();
    }
}

pub async fn log(args: MockLogArgs, offset: UtcOffset) -> Result<u8> {
    report(args.json, work(&args, offset).await)
}

#[cfg(test)]
mod tests {
    use serde_json::Value;
    use time::UtcOffset;

    use super::{Line, matches, moment, newest_first, statuses};

    #[test]
    fn lines_of_one_run_keep_their_order_and_runs_are_mixed_by_time() {
        let line = |run, seq, at| Line {
            at,
            run,
            seq,
            mock: String::new(),
            row: Value::Null,
        };
        // Call 5 finishes after line 6, which its code logs midway, so it carries a later time.
        let mut lines = vec![line(1, 5, 789), line(2, 1, 790), line(1, 6, 788)];
        newest_first(&mut lines);
        let order: Vec<_> = lines.iter().map(|one| (one.run, one.seq)).collect();
        assert_eq!(order, [(2, 1), (1, 6), (1, 5)]);
    }

    #[test]
    fn a_path_pattern_covers_the_whole_path() {
        for (pattern, path, is_match) in [
            ("/orders/*", "/orders/7", true),
            ("/orders/*", "/Orders/7/items", true),
            ("/orders/?", "/orders/7", true),
            ("/orders/?", "/orders/17", false),
            ("/orders", "/orders/7", false),
            ("*/items", "/orders/7/items", true),
            ("*", "", true),
            ("/đơn/*", "/ĐƠN/1", true),
        ] {
            assert_eq!(matches(pattern, path), is_match, "{pattern} {path}");
        }
    }

    #[test]
    fn times_and_statuses_are_read() {
        let offset = UtcOffset::from_hms(7, 0, 0).unwrap();
        assert_eq!(moment("1970-01-01 07:00", offset).unwrap(), 0);
        assert_eq!(moment("1970-01-01T00:00:01Z", offset).unwrap(), 1_000);
        assert!(moment("2h", offset).unwrap() < moment("30s", offset).unwrap());
        assert!(moment("yesterday", offset).is_err());
        assert_eq!(statuses("5xx").unwrap(), (500, 599));
        assert_eq!(statuses("404").unwrap(), (404, 404));
        assert!(statuses("9xx").is_err());
    }
}
