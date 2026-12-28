//! Iteration data: one row per iteration.

use std::{fmt, sync::Arc};

use s1post_core::Scope;

/// Rows read on demand, for data that should not sit in memory.
pub trait DataRows: Send + Sync + fmt::Debug {
    fn len(&self) -> u32;

    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// `at` is always below `len`. The error is a sentence for the user and stops the run.
    fn row(&self, at: u32) -> Result<Scope, String>;
}

/// What iterations beyond the last row get.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Beyond {
    /// Reuse the last row.
    #[default]
    Last,
    /// Start over from the first row.
    Loop,
    /// Run no iteration beyond the number of rows.
    Stop,
}

#[derive(Clone, Debug)]
pub enum Rows {
    Listed(Arc<[Scope]>),
    Read(Arc<dyn DataRows>),
}

impl Default for Rows {
    fn default() -> Self {
        Vec::new().into()
    }
}

impl From<Vec<Scope>> for Rows {
    fn from(rows: Vec<Scope>) -> Self {
        Self::Listed(rows.into())
    }
}

impl Rows {
    pub fn len(&self) -> u32 {
        match self {
            Self::Listed(rows) => u32::try_from(rows.len()).unwrap_or(u32::MAX),
            Self::Read(rows) => rows.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Rows already in memory.
    pub fn listed(&self) -> &[Scope] {
        match self {
            Self::Listed(rows) => rows,
            Self::Read(_) => &[],
        }
    }

    /// Iterations to run when the user wants `wanted`; `None` means one per row.
    pub fn laps(&self, wanted: Option<u32>, beyond: Beyond) -> u32 {
        let rows = self.len();
        let laps = wanted.unwrap_or(rows.max(1));
        match beyond {
            Beyond::Stop if rows > 0 => laps.min(rows),
            _ => laps,
        }
    }

    /// The row of iteration `iteration`, from 0. Without data it is an empty row.
    pub fn at(&self, iteration: u32, beyond: Beyond) -> Result<Scope, String> {
        let rows = self.len();
        if rows == 0 {
            return Ok(Scope::default());
        }
        let at = match beyond {
            Beyond::Loop => iteration % rows,
            Beyond::Last | Beyond::Stop => iteration.min(rows - 1),
        };
        match self {
            Self::Listed(listed) => Ok(listed[at as usize].clone()),
            Self::Read(read) => read.row(at),
        }
    }
}
