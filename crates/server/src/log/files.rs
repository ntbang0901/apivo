//! The log kept on disk: `logs/server.log` and up to four older files of 10 MB.

use std::{
    fs::{self, File, OpenOptions},
    io::Write as _,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

const LARGEST: u64 = 10 << 20;
const FILES: usize = 5;

fn file(data: &Path, age: usize) -> PathBuf {
    let name = match age {
        0 => "server.log".to_owned(),
        _ => format!("server.log.{age}"),
    };
    data.join("logs").join(name)
}

pub struct Rotating {
    data: PathBuf,
    open: Mutex<Option<(File, u64)>>,
}

impl Rotating {
    pub fn new(data: &Path) -> Self {
        Self {
            data: data.to_owned(),
            open: Mutex::new(None),
        }
    }

    /// A line that cannot be written is left to stdout: logging never stops the server.
    pub fn append(&self, line: &str) {
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        if open.as_ref().is_some_and(|(_, size)| *size >= LARGEST) {
            *open = None;
            for age in (1..FILES).rev() {
                let _ = fs::rename(file(&self.data, age - 1), file(&self.data, age));
            }
        }
        if open.is_none() {
            *open = start(&file(&self.data, 0));
        }
        if let Some((file, size)) = open.as_mut()
            && writeln!(file, "{line}").is_ok()
        {
            *size += line.len() as u64 + 1;
        }
    }
}

fn start(path: &Path) -> Option<(File, u64)> {
    crate::data::open::private_dir(path.parent()?).ok()?;
    let mut options = OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let file = options.open(path).ok()?;
    let size = file.metadata().ok()?.len();
    Some((file, size))
}

/// Every line kept, oldest first.
pub fn read(data: &Path) -> Vec<String> {
    (0..FILES)
        .rev()
        .filter_map(|age| fs::read_to_string(file(data, age)).ok())
        .flat_map(|text| text.lines().map(str::to_owned).collect::<Vec<_>>())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_oldest_file_is_dropped_and_lines_stay_in_order() {
        let dir = tempfile::tempdir().unwrap();
        let log = Rotating::new(dir.path());
        let filler = "x".repeat(1 << 20);
        for n in 0..70 {
            log.append(&format!("{n:03} {filler}"));
        }
        let kept = read(dir.path());
        let numbers: Vec<usize> = kept.iter().map(|line| line[..3].parse().unwrap()).collect();
        assert!(
            numbers.is_sorted() && numbers.last() == Some(&69),
            "{numbers:?}"
        );
        assert!(numbers[0] > 0, "the oldest were dropped");
        assert_eq!(
            fs::read_dir(dir.path().join("logs")).unwrap().count(),
            FILES
        );
    }
}
