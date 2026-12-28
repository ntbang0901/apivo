//! The app log: failures of the app, for users to read or attach to a bug report.

mod scrub;
mod share;

use std::{
    backtrace::Backtrace,
    fs::{self, OpenOptions},
    io::{self, Write},
    panic::{self, PanicHookInfo},
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
    thread,
};

pub(crate) use scrub::{frames, scrub};

/// A file this large is put aside and a new one started.
const LIMIT: u64 = 1024 * 1024;
/// Old files kept.
const KEPT: usize = 2;

#[derive(Clone, Debug)]
pub struct Diary {
    dir: PathBuf,
    limit: u64,
}

impl Diary {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            dir: data_dir.join("logs"),
            limit: LIMIT,
        }
    }

    /// The file being written.
    pub fn file(&self) -> PathBuf {
        self.aged(0)
    }

    /// Records one entry. A failed write is ignored: a broken log must not break anything else.
    pub fn note(&self, what: &str) {
        let _ = self.write(what);
    }

    /// The last lines, with everything specific to this machine removed.
    pub(crate) fn to_share(&self) -> String {
        share::tail(&fs::read_to_string(self.file()).unwrap_or_default())
    }

    /// From now on a panic anywhere in this program leaves a trace.
    pub fn watch_panics(&self) {
        let diary = self.clone();
        let before = panic::take_hook();
        panic::set_hook(Box::new(move |panic| {
            diary.note(&describe(panic));
            before(panic);
        }));
    }

    fn write(&self, what: &str) -> io::Result<()> {
        static TURN: Mutex<()> = Mutex::new(());
        let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        fs::create_dir_all(&self.dir)?;
        let file = self.file();
        if fs::metadata(&file).is_ok_and(|file| file.len() >= self.limit) {
            for age in (0..KEPT).rev() {
                // The first time there are not yet enough old files.
                let _ = fs::rename(self.aged(age), self.aged(age + 1));
            }
        }
        let at = s1post_dynamic::iso_timestamp();
        let what = what.trim_end().replace('\n', "\n    ");
        let mut file = OpenOptions::new().create(true).append(true).open(file)?;
        file.write_all(format!("{at}  {what}\n").as_bytes())
    }

    fn aged(&self, age: usize) -> PathBuf {
        self.dir.join(match age {
            0 => "s1post.log".into(),
            age => format!("s1post.{age}.log"),
        })
    }
}

fn describe(panic: &PanicHookInfo<'_>) -> String {
    let place = panic.location().map(ToString::to_string);
    let place = scrub(&place.unwrap_or_default());
    let why = scrub(panic.payload_as_str().unwrap_or_default());
    let thread = thread::current();
    let thread = thread.name().unwrap_or("unnamed");
    let trace = scrub::our_functions(&Backtrace::force_capture().to_string());
    format!("crashed at {place} (thread {thread}): {why}\n{trace}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_file_is_put_away_and_the_oldest_one_goes() {
        let dir = tempfile::tempdir().unwrap();
        let mut diary = Diary::new(dir.path());
        diary.limit = 20;
        for what in ["một", "hai", "ba", "bốn"] {
            diary.note(what);
        }
        let read = |age| fs::read_to_string(diary.aged(age)).unwrap_or_default();
        assert!(read(0).ends_with("  bốn\n"), "{}", read(0));
        assert!(read(1).ends_with("  ba\n"));
        assert!(read(2).ends_with("  hai\n"));
        assert_eq!(fs::read_dir(diary.dir).unwrap().count(), 3);
    }

    #[test]
    fn later_lines_of_an_entry_do_not_look_like_new_entries() {
        let dir = tempfile::tempdir().unwrap();
        let diary = Diary::new(dir.path());
        diary.note("hỏng\nở đây\n");
        let text = fs::read_to_string(diary.file()).unwrap();
        assert!(text.ends_with("  hỏng\n    ở đây\n"), "{text}");
    }

    #[test]
    fn a_panic_leaves_where_it_happened_but_not_the_value_it_choked_on() {
        let dir = tempfile::tempdir().unwrap();
        let diary = Diary::new(dir.path());
        diary.watch_panics();
        let choke = || "x".parse::<u32>().map_err(|_| "mật khẩu").unwrap();
        thread::Builder::new()
            .name("thử".into())
            .spawn(choke)
            .unwrap()
            .join()
            .unwrap_err();
        let text = fs::read_to_string(diary.file()).unwrap();
        assert!(text.contains(concat!(file!(), ":")), "{text}");
        assert!(text.contains("(thread thử)"), "{text}");
        assert!(text.contains("`Result::unwrap()`"), "{text}");
        assert!(text.contains("s1post_service::diary::tests"), "{text}");
        assert!(!text.contains("mật khẩu"), "{text}");
    }
}
