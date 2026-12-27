//! Nơi chạy lệnh của hệ điều hành, thật hay đóng vai.

use std::{
    fs,
    io::{self, Write as _},
    path::PathBuf,
    process::{Command, Stdio},
};

/// Nơi chạy lệnh của hệ điều hành.
pub(super) struct System {
    pub(super) home: PathBuf,
    pub(super) record: bool,
}

impl System {
    /// Ghi lệnh vào `lenh.txt` thay vì chạy khi đang thử.
    pub(super) fn run(&self, program: &str, args: &[&str]) -> Result<(), String> {
        if self.record {
            return self
                .note(&format!("{program} {}", args.join(" ")))
                .map_err(|error| error.to_string());
        }
        let done = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .output()
            .map_err(|error| format!("không chạy được {program}: {error}"))?;
        match done.status.success() {
            true => Ok(()),
            false => Err(format!(
                "{program} báo lỗi: {}",
                String::from_utf8_lossy(&done.stderr).trim()
            )),
        }
    }

    fn note(&self, line: &str) -> io::Result<()> {
        fs::create_dir_all(&self.home)?;
        let mut file = fs::File::options()
            .create(true)
            .append(true)
            .open(self.home.join("lenh.txt"))?;
        writeln!(file, "{line}")
    }
}
