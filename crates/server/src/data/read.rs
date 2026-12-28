//! A few read-only connections. Each call runs inside one read transaction, so the sequence number
//! and the content are from the same moment.

use std::{
    path::Path,
    sync::{Arc, Mutex, PoisonError},
};

use rusqlite::Connection;
use tokio::sync::Semaphore;

use crate::door::error::Trouble;

const CONNECTIONS: usize = 4;

#[derive(Clone)]
pub struct Readers {
    idle: Arc<Mutex<Vec<Connection>>>,
    turns: Arc<Semaphore>,
}

/// Returns the connection to the pool even when the read panics.
struct Borrowed {
    idle: Arc<Mutex<Vec<Connection>>>,
    db: Option<Connection>,
}

impl Drop for Borrowed {
    fn drop(&mut self) {
        if let Some(db) = self.db.take() {
            let mut idle = self.idle.lock().unwrap_or_else(PoisonError::into_inner);
            idle.push(db);
        }
    }
}

impl Readers {
    pub fn open(path: &Path) -> Result<Self, Trouble> {
        let idle = (0..CONNECTIONS)
            .map(|_| {
                let db = super::open::connect(path, false)?;
                db.pragma_update(None, "query_only", true)?;
                Ok(db)
            })
            .collect::<Result<Vec<_>, Trouble>>()?;
        Ok(Self {
            idle: Arc::new(Mutex::new(idle)),
            turns: Arc::new(Semaphore::new(CONNECTIONS)),
        })
    }

    pub async fn read<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Connection) -> Result<T, Trouble> + Send + 'static,
    ) -> Result<T, Trouble> {
        let turn = self
            .turns
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| Trouble::busy())?;
        let idle = self.idle.clone();
        let run = move || {
            let _turn = turn;
            let db = idle.lock().unwrap_or_else(PoisonError::into_inner).pop();
            let borrowed = Borrowed { idle, db };
            let Some(db) = &borrowed.db else {
                return Err(Trouble::busy());
            };
            let snapshot = db.unchecked_transaction()?;
            work(&snapshot)
        };
        tokio::task::spawn_blocking(run)
            .await
            .unwrap_or_else(|_| Err(Trouble::Internal("a read panicked".into())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::open;

    #[tokio::test]
    async fn a_reader_cannot_write() {
        let dir = tempfile::tempdir().unwrap();
        drop(open::prepare(dir.path()).unwrap());
        let readers = Readers::open(&dir.path().join(open::SERVER_DB)).unwrap();
        let wrote = readers
            .read(|db| Ok(db.execute("DELETE FROM meta", [])?))
            .await;
        assert!(wrote.is_err());
    }
}
