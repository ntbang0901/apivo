//! Một dòng trong `crontab`, cho máy Linux không có systemd.

use std::{
    fs,
    io::Write as _,
    process::{Command, Stdio},
};

use super::{Call, System};

const BEGIN: &str = "# s1post monitor: bắt đầu";
const END: &str = "# s1post monitor: kết thúc";

fn read(system: &System) -> String {
    if system.record {
        return fs::read_to_string(system.home.join("crontab")).unwrap_or_default();
    }
    let listed = Command::new("crontab").arg("-l").output();
    match listed {
        Ok(done) if done.status.success() => String::from_utf8_lossy(&done.stdout).into_owned(),
        // Chưa có crontab nào cũng là một mã lỗi.
        _ => String::new(),
    }
}

fn write(system: &System, table: &str) -> Result<(), String> {
    let failed = |error: std::io::Error| format!("không ghi được crontab: {error}");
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
        false => Err("crontab không nhận bảng lịch mới".into()),
    }
}

/// Bảng lịch khi bỏ phần của app.
fn without_ours(table: &str) -> String {
    let mut inside = false;
    let mut kept = String::new();
    for line in table.lines() {
        match line {
            BEGIN => inside = true,
            END => inside = false,
            line if !inside => {
                kept.push_str(line);
                kept.push('\n');
            }
            _ => {}
        }
    }
    kept
}

fn shell_quoted(text: &str) -> String {
    // cron đọc `%` là xuống dòng.
    format!("'{}'", text.replace('\'', "'\\''")).replace('%', "\\%")
}

fn block(call: &Call<'_>) -> String {
    let data = shell_quoted(&call.data.to_string_lossy());
    let program = shell_quoted(&call.program.to_string_lossy());
    // `sh` không đặt được tên gọi của chương trình, mà app cần tên đó để là lệnh `s1post`.
    format!(
        "{BEGIN}\n* * * * * S1POST_DATA={data} /bin/bash -c 'exec -a s1post \"$0\" monitor tick' {program}\n{END}\n"
    )
}

pub(super) fn installed(system: &System) -> bool {
    read(system).lines().any(|line| line == BEGIN)
}

pub(super) fn install(system: &System, call: &Call<'_>) -> Result<(), String> {
    let table = without_ours(&read(system)) + &block(call);
    write(system, &table)
}

pub(super) fn uninstall(system: &System) -> Result<(), String> {
    match installed(system) {
        true => write(system, &without_ours(&read(system))),
        false => Ok(()),
    }
}

pub(super) fn is_stale(system: &System, call: &Call<'_>) -> bool {
    let table = read(system);
    let ours = format!(
        "S1POST_DATA={} ",
        shell_quoted(&call.data.to_string_lossy())
    );
    installed(system) && !table.contains(&block(call)) && table.contains(&ours)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_lines_of_the_app_are_replaced() {
        let table = format!("0 1 * * * sao-luu\n{BEGIN}\ncũ\n{END}\n@daily don\n");
        assert_eq!(without_ours(&table), "0 1 * * * sao-luu\n@daily don\n");
    }
}
