//! Writes several items as one operation: either all succeed or no file changes.

use std::{
    fs,
    path::{Path, PathBuf},
    thread,
};

use super::{
    Entry, StoreError, Workspace,
    disk::{self, Flush},
    link::Batch,
    mock_files,
};
use crate::Doc;

/// New content of one item.
#[derive(Clone, Debug)]
pub struct Save {
    pub id: String,
    pub doc: Doc,
    /// The version on disk that the user saw. `None` means the one the app just read.
    pub expected: Option<String>,
}

/// Each file has to wait for the drive to take it, so several files are written at once.
const WRITERS: usize = 16;

struct Job {
    entry: Entry,
    name: String,
    text: String,
    /// `None` when the file does not exist yet, like the globals of a new workspace.
    old: Option<Vec<u8>>,
    /// Files that go with `text`: new content, or `None` to delete.
    beside: Vec<(PathBuf, Option<String>)>,
}

/// What has been done to files, to undo it if something fails halfway.
enum Done {
    Written(PathBuf, Option<Vec<u8>>),
    Moved { from: PathBuf, to: PathBuf },
}

impl Workspace {
    /// Overwrites several items at once and returns the new version of each, in order.
    pub fn save_all(&mut self, saves: Vec<Save>) -> Result<Vec<String>, StoreError> {
        let batch: Batch<'_> = saves
            .iter()
            .map(|save| (save.id.as_str(), &save.doc))
            .collect();
        let mut jobs = vec![];
        for save in &saves {
            let expected = save.expected.as_deref();
            let (entry, text) = self.check_save(&save.id, &save.doc, expected, &batch)?;
            if disk::revision(text.as_bytes()) == entry.file {
                continue;
            }
            let old = match entry.path.exists() {
                true => Some(disk::read(&entry.path)?),
                false => None,
            };
            let home = entry.home();
            let changed = mock_files::changed(home, &save.doc)?;
            let dropped = mock_files::dropped(home, &entry.doc, &save.doc);
            let beside = changed
                .into_iter()
                .map(|(path, code)| (path, Some(code.to_owned())))
                .chain(dropped.into_iter().map(|path| (path, None)))
                .collect();
            jobs.push(Job {
                beside,
                name: save.doc.name().to_owned(),
                entry,
                text,
                old,
            });
        }
        // Renaming the parent folder first would make the children's paths wrong.
        jobs.sort_by_key(|job| std::cmp::Reverse(job.entry.home().components().count()));
        let drafts = prepare(&jobs)?;
        let mut done = vec![];
        if let Err(error) = self.replace(jobs, &drafts, &mut done) {
            undo(done);
            discard(&drafts);
            self.reload()?;
            return Err(error);
        }
        self.reload()?;
        saves
            .iter()
            .map(|save| Ok(self.get(&save.id)?.revision.clone()))
            .collect()
    }

    fn replace(
        &self,
        jobs: Vec<Job>,
        drafts: &[PathBuf],
        done: &mut Vec<Done>,
    ) -> Result<(), StoreError> {
        let mut renames = vec![];
        for (job, draft) in jobs.into_iter().zip(drafts) {
            for (path, text) in &job.beside {
                let old = fs::read(path).ok();
                match text {
                    Some(text) => disk::write(path, text)?,
                    None => fs::remove_file(path).map_err(disk::at(path))?,
                }
                done.push(Done::Written(path.clone(), old));
            }
            fs::rename(draft, &job.entry.path).map_err(disk::at(&job.entry.path))?;
            done.push(Done::Written(job.entry.path.clone(), job.old));
            renames.push((job.entry, job.name));
        }
        for (entry, name) in renames {
            let path = self.rename_file(&entry, &name)?;
            if path != entry.path {
                let to = entry.home_at(&path).to_owned();
                let from = entry.home().to_owned();
                done.push(Done::Moved { from, to });
            }
        }
        Ok(())
    }
}

/// Writes the new content to temporary files first. This is the slowest and most fragile part, for
/// example on a full disk.
fn prepare(jobs: &[Job]) -> Result<Vec<PathBuf>, StoreError> {
    let write = |job: &Job| disk::prepare(&job.entry.path, &job.text, Flush::Later);
    let size = jobs.len().div_ceil(WRITERS).max(1);
    let results: Vec<Result<PathBuf, StoreError>> = thread::scope(|scope| {
        let workers: Vec<_> = jobs
            .chunks(size)
            .map(|jobs| scope.spawn(move || jobs.iter().map(write).collect::<Vec<_>>()))
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().unwrap_or_default())
            .collect()
    });
    let mut drafts = vec![];
    let mut problem = None;
    for result in results {
        match result {
            Ok(draft) => drafts.push(draft),
            Err(error) => problem = Some(error),
        }
    }
    let flushed = drafts.last().map_or(Ok(()), |last| disk::flush(last));
    match problem.or(flushed.err()) {
        Some(error) => {
            discard(&drafts);
            Err(error)
        }
        None if drafts.len() < jobs.len() => {
            discard(&drafts);
            Err(StoreError::Refused("could not write the files".into()))
        }
        None => Ok(drafts),
    }
}

fn discard(drafts: &[PathBuf]) {
    for draft in drafts {
        let _ = fs::remove_file(draft);
    }
}

fn undo(done: Vec<Done>) {
    for step in done.into_iter().rev() {
        // Already unwinding another error, so carry on past what cannot be undone, to save the
        // remaining files.
        let _ = match step {
            Done::Moved { from, to } => disk::relocate(&to, &from),
            Done::Written(path, Some(old)) => restore(&path, &old),
            Done::Written(path, None) => fs::remove_file(&path).map_err(disk::at(&path)),
        };
    }
}

fn restore(path: &Path, old: &[u8]) -> Result<(), StoreError> {
    match std::str::from_utf8(old) {
        Ok(text) => disk::write(path, text),
        Err(_) => fs::write(path, old).map_err(disk::at(path)),
    }
}
