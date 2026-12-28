//! One `crontab` line, for Linux without systemd.

use std::{
    fs,
    io::Write as _,
    process::{Command, Stdio},
};

use super::{Call, System};

const BEGIN: &str = "# s1post monitor: begin";
const END: &str = "# s1post monitor: end";
/// Markers written by earlier versions, still in users' crontabs.
const OLD_BEGIN: &str = "# s1post monitor: bắt đầu";
const OLD_END: &str = "# s1post monitor: kết thúc";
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
            BEGIN | OLD_BEGIN => inside = true,
            END | OLD_END => inside = false,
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
    // `sh` cannot set a program's name, and the app needs that name to act as the `s1post` command.
    format!(
        "{BEGIN}\n* * * * * S1POST_DATA={data} /bin/bash -c 'exec -a s1post \"$0\" {CALL}' {program}\n{END}\n"
    )
}

fn has_ours(table: &str) -> bool {
    table.lines().any(|line| line == BEGIN || line == OLD_BEGIN)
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
    let ours = format!(
        "S1POST_DATA={} ",
        shell_quoted(&call.data.to_string_lossy())
    );
    has_ours(&table) && !table.contains(&block(call)) && table.contains(&ours)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn only_the_lines_of_the_app_are_replaced() {
        let ours = "* * * * * /bin/bash -c 'exec -a s1post \"$0\" monitor tick' '/opt/s1post'";
        let table = format!("0 1 * * * sao-luu\n{BEGIN}\n{ours}\n{END}\n@daily don\n");
        assert_eq!(without_ours(&table), "0 1 * * * sao-luu\n@daily don\n");
    }

    #[test]
    fn lines_of_the_user_survive_a_lost_end_mark() {
        let call = Call {
            program: Path::new("/opt/s1post"),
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
        let table = format!("{OLD_BEGIN}\n{ours}\n{OLD_END}\n@daily don\n");
        assert!(has_ours(&table));
        assert_eq!(without_ours(&table), "@daily don\n");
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
