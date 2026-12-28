//! Writes files: checked before a run, and an interrupted write never loses the old content.

use std::{
    ffi::OsStr,
    fs::{self, File, OpenOptions},
    io::{self, BufWriter, ErrorKind, Read, Seek, SeekFrom, Write},
    path::{self, Path, PathBuf},
    process,
    time::SystemTime,
};

use anyhow::{Context, Error, Result, bail};

pub fn print(bytes: &[u8]) -> Result<()> {
    let mut out = io::stdout().lock();
    match out.write_all(bytes).and_then(|()| out.flush()) {
        // The reading program has closed the pipe, for example when piping into head.
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        result => result.context("cannot write to stdout"),
    }
}

/// A place that will be written.
#[derive(Clone, Debug)]
pub struct Place<'a> {
    /// Flag or report name, used in error messages.
    pub name: String,
    pub path: PathBuf,
    /// The program picked the file name, so on a clash it picks another instead of overwriting.
    pub is_ours: bool,
    /// An input file users commonly overwrite to carry on next time.
    pub may_replace: Vec<&'a Path>,
}

/// Who can read a newly created file. An existing file keeps its permissions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Access {
    Shared,
    /// The owner only, because it holds secrets.
    Private,
}

/// The result of writing several files. One failure must not lose the others.
#[derive(Debug, Default)]
pub struct Written {
    pub files: Vec<PathBuf>,
    pub errors: Vec<Error>,
}

impl Written {
    pub fn add(&mut self, result: Result<PathBuf>) {
        match result {
            Ok(path) => self.files.push(path),
            Err(error) => self.errors.push(error),
        }
    }
}

/// Reports before the run when a place cannot be written or would overwrite another file.
pub fn check(places: &[Place], inputs: &[&Path]) -> Result<()> {
    let targets: Vec<_> = places.iter().map(|place| real(&place.path)).collect();
    for (at, place) in places.iter().enumerate() {
        let Some(path) = &targets[at] else { continue };
        let is_same = |other: &&Path| real(other).as_ref() == Some(path);
        if inputs.iter().any(is_same) && !place.may_replace.iter().any(is_same) {
            bail!(
                "{} would overwrite the input file {}",
                place.name,
                place.path.display()
            );
        }
        if let Some(other) = targets[..at].iter().position(|t| t.as_ref() == Some(path)) {
            let (first, path) = (&places[other].name, place.path.display());
            bail!("{first} and {} both write to {path}", place.name);
        }
    }
    places.iter().try_for_each(|place| try_out(&place.path))
}

/// The real path, to recognise two spellings of one file. `None` for places that keep no content, such as
/// /dev/null.
pub fn real(path: &Path) -> Option<PathBuf> {
    if is_stream(path) {
        return None;
    }
    let target = follow(path);
    let place = target
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty());
    let folder = fs::canonicalize(place.unwrap_or(Path::new(".")));
    let missing = || match (&folder, target.file_name()) {
        (Ok(folder), Some(name)) => folder.join(name),
        _ => path::absolute(&target).unwrap_or(target.clone()),
    };
    Some(fs::canonicalize(&target).unwrap_or_else(|_| missing()))
}

/// An existing folder, or one written as a folder, gets the file `name` inside it.
pub fn inside(path: &Path, name: &str) -> PathBuf {
    let is_folder = path.is_dir() || path.as_os_str().to_string_lossy().ends_with('/');
    if is_folder {
        path.join(name)
    } else {
        path.to_owned()
    }
}

pub fn save(path: &Path, access: Access, content: impl AsRef<[u8]>) -> Result<()> {
    save_with(path, access, |out| out.write_all(content.as_ref()))
}

/// Writes a temporary file and renames it over the target, so the old or the new content is always intact.
pub fn save_with(
    path: &Path,
    access: Access,
    fill: impl FnOnce(&mut dyn Write) -> io::Result<()>,
) -> Result<()> {
    prepare(path)?;
    let replaced = if is_stream(path) {
        open(path).and_then(|file| put(file, fill))
    } else {
        replace(&follow(path), access, fill)
    };
    replaced.with_context(|| cannot_write(path))
}

/// Like [`save_with`], but picks an unused name, starting from `numbered(path, first)`.
pub fn save_new(
    path: &Path,
    first: usize,
    access: Access,
    fill: impl FnOnce(&mut dyn Write) -> io::Result<()>,
) -> Result<PathBuf> {
    let path = reserve(path, first, access)?;
    let saved = save_with(&path, access, fill);
    if saved.is_err() {
        let _ = fs::remove_file(&path);
    }
    saved.map(|()| path)
}

/// Reserves the name with an empty file, because another run starting in the same second picks the same one.
/// Only checking that the file exists would let both see it as free.
pub fn reserve(path: &Path, first: usize, access: Access) -> Result<PathBuf> {
    prepare(path)?;
    for number in first.. {
        let candidate = numbered(path, number);
        match create_new(&candidate, access) {
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            created => {
                created.with_context(|| cannot_write(&candidate))?;
                return Ok(candidate);
            }
        }
    }
    bail!(cannot_write(path))
}

/// Opens a file to be written as the run goes.
pub fn create(path: &Path, access: Access) -> Result<File> {
    prepare(path)?;
    let opened = if access == Access::Private && !path.exists() {
        private(&follow(path))
    } else {
        open(path)
    };
    opened.with_context(|| cannot_write(path))
}

fn replace(
    target: &Path,
    access: Access,
    fill: impl FnOnce(&mut dyn Write) -> io::Result<()>,
) -> io::Result<()> {
    let old = fs::metadata(target).ok();
    let since = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    let unique = since.unwrap_or_default().as_nanos();
    let temporary = target.with_file_name(format!(".s1post-{}-{unique}.tmp", process::id()));
    let access = if old.is_some() {
        Access::Private
    } else {
        access
    };
    let created = create_new(&temporary, access);
    let file = match created {
        // The folder refuses new files but the old file is still writable.
        Err(error) if error.kind() == ErrorKind::PermissionDenied && old.is_some() => {
            return overwrite(target, fill);
        }
        created => created?,
    };
    let finish = || {
        put(file, fill)?;
        if let Some(old) = old {
            fs::set_permissions(&temporary, old.permissions())?;
        }
        // A file mounted into a container on its own cannot be renamed over.
        fs::rename(&temporary, target).or_else(|_| {
            let mut content = File::open(&temporary)?;
            overwrite(target, |out| io::copy(&mut content, out).map(drop))?;
            fs::remove_file(&temporary)
        })
    };
    let finished = finish();
    if finished.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    finished
}

/// Writes straight into the existing file. The new content is appended after the old and only then moved to
/// the front, so running out of space midway leaves the old content intact.
fn overwrite(target: &Path, fill: impl FnOnce(&mut dyn Write) -> io::Result<()>) -> io::Result<()> {
    let mut file = OpenOptions::new().read(true).write(true).open(target)?;
    let old = file.seek(SeekFrom::End(0))?;
    let added = put(file.try_clone()?, fill).and_then(|()| file.stream_position());
    let end = match added {
        Ok(end) => end,
        Err(error) => {
            file.set_len(old)?;
            return Err(error);
        }
    };
    let mut chunk = vec![0; 64 * 1024];
    let mut done = 0;
    while old + done < end {
        file.seek(SeekFrom::Start(old + done))?;
        let read = file.read(&mut chunk)?;
        file.seek(SeekFrom::Start(done))?;
        file.write_all(&chunk[..read])?;
        done += read as u64;
    }
    file.set_len(end - old)?;
    file.sync_all()
}

fn put(file: File, fill: impl FnOnce(&mut dyn Write) -> io::Result<()>) -> io::Result<()> {
    let mut out = BufWriter::new(file);
    fill(&mut out)?;
    let file = out.into_inner().map_err(io::IntoInnerError::into_error)?;
    // Screens and pipes cannot be synced, and need not be.
    let _ = file.sync_all();
    Ok(())
}

fn open(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true).open(path)
}

fn create_new(path: &Path, access: Access) -> io::Result<File> {
    match access {
        Access::Shared => File::create_new(path),
        Access::Private => private(path),
    }
}

fn private(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}

/// Tries opening without leaving a trace, because an empty file looks like a finished write.
fn try_out(path: &Path) -> Result<()> {
    prepare(path)?;
    if is_stream(path) {
        return Ok(());
    }
    // Create and delete at the target, without touching a symlink pointing to it.
    let target = follow(path);
    let tried = match File::create_new(&target) {
        Ok(_) => fs::remove_file(&target),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {
            match OpenOptions::new().append(true).open(&target) {
                // Another run also just tried here and removed it.
                Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
                opened => opened.map(drop),
            }
        }
        Err(error) => Err(error),
    };
    tried.with_context(|| cannot_write(path))
}

/// Pipes, screens and devices: no old content to keep, and they cannot be replaced by another file.
fn is_stream(path: &Path) -> bool {
    let is_device = path.starts_with("/dev") || path.starts_with("/proc");
    is_device || fs::metadata(path).is_ok_and(|about| !about.is_file() && !about.is_dir())
}

/// The final target of a symlink, even when the target does not exist yet.
fn follow(path: &Path) -> PathBuf {
    let mut target = path.to_owned();
    // A symlink loop is left for opening the file to report.
    for _ in 0..40 {
        let Ok(next) = fs::read_link(&target) else {
            break;
        };
        target = target.with_file_name(next);
    }
    target
}

fn prepare(path: &Path) -> Result<()> {
    match path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        Some(parent) => fs::create_dir_all(parent).with_context(|| cannot_write(path)),
        None => Ok(()),
    }
}

fn cannot_write(path: &Path) -> String {
    format!("cannot write {}", path.display())
}

/// `a.json`, then `a-2.json`, `a-3.json`.
pub fn numbered(path: &Path, number: usize) -> PathBuf {
    if number < 2 {
        return path.to_owned();
    }
    let part = |part: Option<&OsStr>| part.unwrap_or_default().to_string_lossy().into_owned();
    let mut name = format!("{}-{number}", part(path.file_stem()));
    if path.extension().is_some() {
        name = format!("{name}.{}", part(path.extension()));
    }
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    fn folder() -> TempDir {
        tempfile::tempdir().unwrap()
    }

    fn names(folder: &TempDir) -> Vec<String> {
        let all = fs::read_dir(folder.path()).unwrap();
        let mut names: Vec<_> = all
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn place(name: &str, path: PathBuf) -> Place<'static> {
        Place {
            name: name.to_owned(),
            path,
            is_ours: false,
            may_replace: vec![],
        }
    }

    #[test]
    fn an_interrupted_write_keeps_the_old_content() {
        let folder = folder();
        let path = folder.path().join("a");
        fs::write(&path, "old").unwrap();
        let failed = save_with(&path, Access::Shared, |out| {
            out.write_all(&[b'x'; 100_000])?;
            Err(io::Error::from(ErrorKind::StorageFull))
        });
        assert!(failed.is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "old");
        assert_eq!(names(&folder), ["a"]);
    }

    #[test]
    fn writing_over_a_file_keeps_one_whole_version() {
        let folder = folder();
        let path = folder.path().join("a");
        fs::write(&path, "old content").unwrap();
        for new in ["x".repeat(200_000), "short".to_owned(), String::new()] {
            overwrite(&path, |out| out.write_all(new.as_bytes())).unwrap();
            assert_eq!(fs::read_to_string(&path).unwrap(), new);
        }
        fs::write(&path, "old content").unwrap();
        let failed = overwrite(&path, |out| {
            out.write_all(&[b'x'; 100_000])?;
            Err(ErrorKind::StorageFull.into())
        });
        assert!(failed.is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "old content");
    }

    #[test]
    fn a_name_chosen_by_us_is_never_taken_twice() {
        let folder = folder();
        let path = folder.path().join("a.json");
        let save = |first, content: &'static str| {
            let saved = save_new(&path, first, Access::Shared, |out| {
                out.write_all(content.as_bytes())
            });
            saved.unwrap().file_name().unwrap().to_owned()
        };
        assert_eq!(save(1, "one"), "a.json");
        assert_eq!(save(1, "two"), "a-2.json");
        assert_eq!(save(2, "three"), "a-3.json");
        assert_eq!(fs::read_to_string(&path).unwrap(), "one");
        let failed = save_new(&path, 1, Access::Private, |_| {
            Err(ErrorKind::StorageFull.into())
        });
        assert!(failed.is_err());
        assert_eq!(names(&folder).len(), 3);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_stays_a_link_and_the_mode_stays_the_same() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let folder = folder();
        let path = |name: &str| folder.path().join(name);
        let mode = |name: &str| fs::metadata(path(name)).unwrap().permissions().mode() & 0o777;
        symlink("thật", path("link")).unwrap();
        check(&[place("a", path("link"))], &[]).unwrap();
        assert_eq!(names(&folder), ["link"]);

        save(&path("link"), Access::Private, "1").unwrap();
        assert_eq!(names(&folder), ["link", "thật"]);
        assert_eq!(fs::read_link(path("link")).unwrap(), Path::new("thật"));
        assert_eq!(mode("thật"), 0o600);

        fs::set_permissions(path("thật"), fs::Permissions::from_mode(0o640)).unwrap();
        save(&path("link"), Access::Private, "2").unwrap();
        assert_eq!(fs::read_to_string(path("thật")).unwrap(), "2");
        assert_eq!(mode("thật"), 0o640);

        // An existing file can still be written in a folder that refuses new ones.
        fs::set_permissions(folder.path(), fs::Permissions::from_mode(0o500)).unwrap();
        let saved = save(&path("link"), Access::Shared, "3");
        fs::set_permissions(folder.path(), fs::Permissions::from_mode(0o700)).unwrap();
        saved.unwrap();
        assert_eq!(fs::read_to_string(path("thật")).unwrap(), "3");
    }

    #[test]
    fn a_place_used_twice_is_found_first() {
        let folder = folder();
        let path = |name: &str| folder.path().join(name);
        fs::write(path("vào"), "x").unwrap();
        let input = path("vào");
        let clash = |places: &[Place]| {
            let error = check(places, &[&input]).unwrap_err().to_string();
            error.replace(&format!("{}/", folder.path().display()), "")
        };
        assert_eq!(
            clash(&[place("json report", path("./vào"))]),
            "json report would overwrite the input file ./vào"
        );
        assert_eq!(
            clash(&[place("a", path("out")), place("b", path("./out"))]),
            "a and b both write to ./out"
        );
        let mut again = place("a", path("vào"));
        again.may_replace.push(&input);
        check(&[again], &[&input]).unwrap();
        let nowhere = || place("a", "/dev/null".into());
        check(&[nowhere(), nowhere()], &[]).unwrap();
        assert_eq!(fs::read_to_string(&input).unwrap(), "x");
        assert_eq!(names(&folder), ["vào"]);
    }

    #[test]
    fn a_place_that_cannot_be_written_is_found_first() {
        let folder = folder();
        fs::write(folder.path().join("file"), "x").unwrap();
        let error = check(&[place("a", folder.path().join("file/a.json"))], &[]);
        let message = error.unwrap_err().to_string();
        assert!(
            message.starts_with("cannot write") && message.ends_with("file/a.json"),
            "{message}"
        );
        assert!(check(&[place("a", folder.path().to_owned())], &[]).is_err());
    }

    #[test]
    fn a_folder_gets_a_file_inside() {
        let folder = folder();
        assert_eq!(inside(folder.path(), "a"), folder.path().join("a"));
        assert_eq!(inside(Path::new("chưa/có/"), "a"), Path::new("chưa/có/a"));
        assert_eq!(inside(Path::new("chưa/có"), "a"), Path::new("chưa/có"));
    }
}
