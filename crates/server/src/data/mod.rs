//! The store: a folder with two SQLite files and the large content.

pub mod blob;
pub mod clean;
pub mod epoch;
pub mod open;
pub mod read;
pub mod write;

use std::{
    fs::File,
    path::{Path, PathBuf},
    sync::Arc,
};

pub use blob::Blobs;
pub use read::Readers;
pub use write::{Changes, Tx, Writer};

use crate::{clock::Clock, door::error::Trouble};

pub struct Store {
    pub dir: PathBuf,
    pub writer: Writer,
    pub readers: Readers,
    /// A separate writer for `runs.db`, so counters and run results do not slow down pushes.
    pub runs: Writer,
    pub blobs: Arc<Blobs>,
    pub clock: Clock,
    _lock: File,
}

impl Store {
    /// Opens and upgrades the store in `dir`. `notify` is called after every write that changed
    /// something.
    pub fn open(
        dir: &Path,
        clock: Clock,
        notify: Box<dyn Fn(Changes) + Send>,
    ) -> Result<Self, Trouble> {
        open::private_dir(dir)?;
        let lock = open::lock(dir)?;
        let db = open::prepare(dir)?;
        let blobs = Arc::new(Blobs::open(dir)?);
        let writer = Writer::start(write::Writing {
            db,
            clock: clock.clone(),
            blobs: blobs.clone(),
            notify,
            watch_clock: true,
        })?;
        let runs = Writer::start(write::Writing {
            db: open::connect(&dir.join(open::RUNS_DB), false)?,
            clock: clock.clone(),
            blobs: blobs.clone(),
            notify: Box::new(|_| {}),
            watch_clock: false,
        })?;
        Ok(Self {
            readers: Readers::open(&dir.join(open::SERVER_DB))?,
            dir: dir.to_owned(),
            writer,
            runs,
            blobs,
            clock,
            _lock: lock,
        })
    }

    /// Starts a new epoch. `serve` calls it before opening the port, without needing to know why it
    /// started.
    pub async fn new_epoch(&self) -> Result<(), Trouble> {
        self.writer.run(|tx| epoch::start(tx.db, tx.now)).await
    }
}
