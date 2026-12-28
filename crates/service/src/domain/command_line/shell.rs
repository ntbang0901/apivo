//! Terminal của người dùng tìm lệnh ở đâu.

use std::{
    env,
    ffi::OsString,
    io::{self, BufRead, BufReader},
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::Duration,
};

use portable_pty::{CommandBuilder, PtySize, native_pty_system};

use crate::domain::terminal::Shell;

/// File cấu hình của shell có thể dừng lại đợi người dùng, ví dụ hỏi có muốn cập nhật không.
const PATIENCE: Duration = Duration::from_secs(5);
const MARK: &str = "<s1post>";

/// App mở từ Finder không có `PATH` mà terminal có, nên phải hỏi chính shell.
pub(crate) fn search_path(shell: &Shell) -> Vec<PathBuf> {
    let asked = program(shell).and_then(|shell| ask(&shell, PATIENCE));
    let path = asked.or_else(|| env::var_os("PATH")).unwrap_or_default();
    env::split_paths(&path).collect()
}

/// Tên shell, ví dụ `zsh`.
pub(super) fn name(shell: &Shell) -> String {
    let program = program(shell).unwrap_or_else(login);
    let name = program.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

fn program(shell: &Shell) -> Option<PathBuf> {
    match shell {
        Shell::Off => None,
        Shell::Login => Some(login()),
        Shell::Program(path) => Some(path.clone()),
    }
}

fn login() -> PathBuf {
    CommandBuilder::new_default_prog().get_shell().into()
}

/// Shell chạy trong một terminal của riêng nó. Không có thì shell tương tác giành luôn terminal đã mở
/// app.
fn ask(shell: &Path, patience: Duration) -> Option<OsString> {
    let pty = native_pty_system().openpty(PtySize::default()).ok()?;
    let mut command = CommandBuilder::new(shell);
    let question = format!("echo '{MARK}'; echo \"$PATH\"; echo '{MARK}'");
    command.args(["-l", "-i", "-c", &question]);
    let mut child = pty.slave.spawn_command(command).ok()?;
    drop(pty.slave);
    let mut printed = BufReader::new(pty.master.try_clone_reader().ok()?);
    let (sender, answer) = mpsc::channel();
    thread::spawn(move || {
        let _ = sender.send(marked(&mut printed));
        // Trên macOS, shell chỉ tắt hẳn sau khi mọi chữ nó in ra đã được đọc.
        let _ = io::copy(&mut printed, &mut io::sink());
    });
    let path = answer.recv_timeout(patience).ok().flatten();
    let _ = child.kill();
    let _ = child.wait();
    path
}

/// Dòng nằm ngay sau dấu mốc, vì file cấu hình có thể in thêm nhiều thứ khác ở trước.
fn marked(printed: impl BufRead) -> Option<OsString> {
    let lines = printed.split(b'\n').map_while(Result::ok);
    let lines = lines.map(|line| String::from_utf8_lossy(&line).trim_end().to_owned());
    let path = lines.skip_while(|line| line != MARK).nth(1)?;
    path.contains('/').then(|| path.into())
}

/// Lệnh chạy một lần để shell này tìm lệnh cả trong `dir`.
pub(super) fn fix(shell: &str, dir: &Path) -> String {
    let home = env::home_dir().filter(|home| home.is_absolute());
    let inside = home.and_then(|home| Some(Path::new("$HOME").join(dir.strip_prefix(home).ok()?)));
    let dir = inside.unwrap_or_else(|| dir.to_owned());
    let dir = dir.display();
    let file = match shell {
        "fish" => return format!("fish_add_path \"{dir}\""),
        "zsh" => "~/.zshrc",
        // Terminal trên macOS mở shell đăng nhập, và bash khi đó không đọc .bashrc.
        "bash" if cfg!(target_os = "macos") => "~/.bash_profile",
        "bash" => "~/.bashrc",
        _ => "~/.profile",
    };
    let line = format!("export PATH=\"{dir}:$PATH\"").replace('\'', r"'\''");
    // File của người dùng có thể không kết thúc bằng dấu xuống dòng.
    format!("printf '\\n%s\\n' '{line}' >> {file}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_line_after_the_mark_is_the_path() {
        let printed = "Chào bạn\r\n+ echo <s1post>\r\n<s1post>\r\n/a:/b c\r\n<s1post>\r\n";
        assert_eq!(marked(printed.as_bytes()), Some("/a:/b c".into()));
        assert_eq!(marked("chết giữa chừng\r\n".as_bytes()), None);
        assert_eq!(marked("<s1post>\r\n$env.PATH\r\n".as_bytes()), None);
    }

    #[test]
    fn each_shell_gets_a_command_it_understands() {
        let dir = env::home_dir().unwrap().join(".local/bin");
        let line = r#"'export PATH="$HOME/.local/bin:$PATH"'"#;
        assert_eq!(
            fix("zsh", &dir),
            format!(r"printf '\n%s\n' {line} >> ~/.zshrc")
        );
        assert_eq!(fix("fish", &dir), r#"fish_add_path "$HOME/.local/bin""#);
        assert_eq!(
            fix("dash", Path::new("/kho của An's")),
            r#"printf '\n%s\n' 'export PATH="/kho của An'\''s:$PATH"' >> ~/.profile"#
        );
    }

    /// Shell giả chạy `script`. Hỏi xong trong vài giây, nếu không thì coi như treo.
    #[cfg(unix)]
    fn answer_of(script: &str) -> Option<OsString> {
        use std::{fs, os::unix::fs::PermissionsExt};

        let dir = tempfile::tempdir().unwrap();
        let shell = dir.path().join("zsh");
        fs::write(&shell, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&shell, fs::Permissions::from_mode(0o755)).unwrap();
        let (sender, answer) = mpsc::channel();
        thread::spawn(move || sender.send(ask(&shell, Duration::from_millis(500))));
        let answer = answer.recv_timeout(Duration::from_secs(10));
        answer.expect("hỏi shell mà bị treo")
    }

    #[cfg(unix)]
    #[test]
    fn a_shell_that_never_answers_is_not_waited_for() {
        assert_eq!(answer_of("read câu_trả_lời"), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_shell_that_keeps_talking_after_the_answer_still_ends() {
        let talk = "trap '' HUP; echo '<s1post>'; echo /a; sleep 0.1; echo còn nữa";
        assert_eq!(answer_of(talk), Some("/a".into()));
    }
}
