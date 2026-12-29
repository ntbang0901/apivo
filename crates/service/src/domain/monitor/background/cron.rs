//! One `crontab` line, for Linux without systemd.

use std::{
    fs,
    io::Write as _,
    path::Path,
    process::{Command, Stdio},
};

use super::{Call, System, earlier_data};

const BEGIN: &str = "# apivo monitor: begin";
const END: &str = "# apivo monitor: end";
/// Markers written by earlier versions, under the earlier name of the app, still in users'
/// crontabs.
const OLD_BEGINS: [&str; 2] = ["# s1post monitor: begin", "# s1post monitor: bắt đầu"];
const OLD_ENDS: [&str; 2] = ["# s1post monitor: end", "# s1post monitor: kết thúc"];
/// Present in every schedule line the app writes.
const CALL: &str = "monitor tick";

/// The current table. An error must not count as empty, since writing an empty table would delete
/// the user's schedules.
fn read(system: &System) -> Result<String, String> {
    if system.record {
        return Ok(fs::read_to_string(system.home.join("crontab")).unwrap_or_default());
    }
    let listed = Command::new("crontab")
        .arg("-l")
        .env("LC_ALL", "C")
        .output()
        .map_err(|error| format!("could not run crontab: {error}"))?;
    match listed.status.success() {
        true => as_table(listed.stdout),
        false => no_table(&String::from_utf8_lossy(&listed.stderr)),
    }
}

fn as_table(listed: Vec<u8>) -> Result<String, String> {
    String::from_utf8(listed)
        .map_err(|_| "crontab holds text that is not UTF-8, so the app does not edit it".into())
}

/// Having no crontab is also an error code. busybox says outright it cannot open the file.
fn no_table(why: &str) -> Result<String, String> {
    let is_empty = why.contains("no crontab for") || why.contains("No such file");
    match is_empty {
        true => Ok(String::new()),
        false => Err(format!("could not read crontab: {}", why.trim())),
    }
}

fn write(system: &System, table: &str) -> Result<(), String> {
    let failed = |error: std::io::Error| format!("could not write crontab: {error}");
    if system.record {
        fs::create_dir_all(&system.home).map_err(failed)?;
        return fs::write(system.home.join("crontab"), table).map_err(failed);
    }
    let mut child = Command::new("crontab")
        .arg("-")
        .stdin(Stdio::piped())
        .spawn()
        .map_err(failed)?;
    if let Some(mut input) = child.stdin.take() {
        input.write_all(table.as_bytes()).map_err(failed)?;
    }
    match child.wait().map_err(failed)?.success() {
        true => Ok(()),
        false => Err("crontab rejected the new table".into()),
    }
}

/// The table without the app's part: the two marker lines and the line between. If the user lost
/// the end marker, the following lines are still theirs.
fn without_ours(table: &str) -> String {
    let mut inside = false;
    let mut kept = String::new();
    for line in table.lines() {
        match line {
            line if line == BEGIN || OLD_BEGINS.contains(&line) => inside = true,
            line if line == END || OLD_ENDS.contains(&line) => inside = false,
            line if inside && line.contains(CALL) => inside = false,
            line => {
                inside = false;
                kept.push_str(line);
                kept.push('\n');
            }
        }
    }
    kept
}

fn shell_quoted(text: &str) -> String {
    // cron reads `%` as a newline.
    format!("'{}'", text.replace('\'', "'\\''")).replace('%', "\\%")
}

fn block(call: &Call<'_>) -> String {
    let data = shell_quoted(&call.data.to_string_lossy());
    let program = shell_quoted(&call.program.to_string_lossy());
    // `sh` cannot set a program's name, and the app needs that name to act as the `apivo` command.
    format!(
        "{BEGIN}\n* * * * * APIVO_DATA={data} /bin/bash -c 'exec -a apivo \"$0\" {CALL}' {program}\n{END}\n"
    )
}

fn has_ours(table: &str) -> bool {
    table
        .lines()
        .any(|line| line == BEGIN || OLD_BEGINS.contains(&line))
}

pub(super) fn installed(system: &System) -> bool {
    read(system).is_ok_and(|table| has_ours(&table))
}

pub(super) fn install(system: &System, call: &Call<'_>) -> Result<(), String> {
    let table = without_ours(&read(system)?) + &block(call);
    write(system, &table)
}

pub(super) fn uninstall(system: &System) -> Result<(), String> {
    // Without a crontab command, or without permission, the app cannot have put anything there.
    match read(system) {
        Ok(table) if has_ours(&table) => write(system, &without_ours(&table)),
        _ => Ok(()),
    }
}

pub(super) fn is_stale(system: &System, call: &Call<'_>) -> bool {
    let table = read(system).unwrap_or_default();
    let names = |key: &str, data: &Path| {
        let quoted = shell_quoted(&data.to_string_lossy());
        table.contains(&format!("{key}={quoted} "))
    };
    let is_earlier = earlier_data(call.data)
        .iter()
        .any(|data| names("S1POST_DATA", data));
    let ours = is_earlier || names("APIVO_DATA", call.data);
    has_ours(&table) && !table.contains(&block(call)) && ours
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_lines_of_the_app_are_replaced() {
        let ours = "* * * * * /bin/bash -c 'exec -a apivo \"$0\" monitor tick' '/opt/apivo'";
        let table = format!("0 1 * * * sao-luu\n{BEGIN}\n{ours}\n{END}\n@daily don\n");
        assert_eq!(without_ours(&table), "0 1 * * * sao-luu\n@daily don\n");
    }

    #[test]
    fn lines_of_the_user_survive_a_lost_end_mark() {
        let call = Call {
            program: Path::new("/opt/apivo"),
            data: Path::new("/du-lieu"),
        };
        let cut = block(&call).replace(&format!("{END}\n"), "");
        let table = format!("0 1 * * * sao-luu\n{cut}@daily don\n0 5 * * * gui\n");
        assert_eq!(
            without_ours(&table),
            "0 1 * * * sao-luu\n@daily don\n0 5 * * * gui\n"
        );
    }

    #[test]
    fn lines_written_by_an_earlier_version_are_still_ours() {
        let ours = "* * * * * /bin/bash -c 'exec -a s1post \"$0\" monitor tick' '/opt/s1post'";
        for (begin, end) in OLD_BEGINS.into_iter().zip(OLD_ENDS) {
            let table = format!("{begin}\n{ours}\n{end}\n@daily don\n");
            assert!(has_ours(&table));
            assert_eq!(without_ours(&table), "@daily don\n");
        }
    }

    #[test]
    fn a_line_of_the_earlier_name_is_replaced_for_the_same_data() {
        let home = tempfile::tempdir().unwrap();
        let system = System {
            home: home.path().to_owned(),
            record: true,
        };
        let call = Call {
            program: Path::new("/opt/apivo"),
            data: Path::new("/base/dev.apivo.desktop"),
        };
        let line = "* * * * * S1POST_DATA='/base/dev.s1post.desktop' /bin/bash -c 'exec -a s1post \"$0\" monitor tick' '/opt/s1post'";
        let [begin, end] = [OLD_BEGINS[0], OLD_ENDS[0]];
        write(&system, &format!("{begin}\n{line}\n{end}\n")).unwrap();
        assert!(is_stale(&system, &call));

        install(&system, &call).unwrap();

        assert_eq!(read(&system).unwrap(), block(&call));
        assert!(!is_stale(&system, &call));
    }

    #[test]
    fn a_table_that_cannot_be_read_is_not_taken_for_an_empty_one() {
        for why in [
            "no crontab for lan\n",
            "crontab: can't open 'lan': No such file or directory\n",
        ] {
            assert_eq!(no_table(why).unwrap(), "");
        }
        let why = "You (lan) are not allowed to use this program (crontab)\n";
        assert!(no_table(why).unwrap_err().contains("not allowed"));
        assert!(as_table(b"# caf\xe9\n0 1 * * * sao-luu\n".to_vec()).is_err());
    }
}
