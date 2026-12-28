//! Runs operating system commands, for real or pretended.

use std::{
    fs,
    io::{self, Write as _},
    path::PathBuf,
    process::{Command, Stdio},
};

/// Where operating system commands run.
pub(super) struct System {
    pub(super) home: PathBuf,
    pub(super) record: bool,
}

impl System {
    /// In tests, record commands in `commands.txt` instead of running them.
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
            .map_err(|error| format!("could not run {program}: {error}"))?;
        match done.status.success() {
            true => Ok(()),
            false => Err(format!(
                "{program} failed: {}",
                String::from_utf8_lossy(&done.stderr).trim()
            )),
        }
    }

    fn note(&self, line: &str) -> io::Result<()> {
        fs::create_dir_all(&self.home)?;
        let mut file = fs::File::options()
            .create(true)
            .append(true)
            .open(self.home.join("commands.txt"))?;
        writeln!(file, "{line}")
    }
}
