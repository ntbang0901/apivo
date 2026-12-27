//! Dữ liệu của các vòng: mỗi vòng một dòng.

use std::{fmt, sync::Arc};

use s1post_core::Scope;

/// Dòng đọc khi cần, cho dữ liệu không nên nằm sẵn trong bộ nhớ.
pub trait DataRows: Send + Sync + fmt::Debug {
    fn len(&self) -> u32;

    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// `at` luôn nhỏ hơn `len`. Lỗi là câu nói cho người dùng và dừng cả lần chạy.
    fn row(&self, at: u32) -> Result<Scope, String>;
}

/// Số vòng nhiều hơn số dòng thì các vòng sau lấy gì.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Beyond {
    /// Dùng lại dòng cuối.
    #[default]
    Last,
    /// Quay lại dòng đầu.
    Loop,
    /// Không chạy vòng nào quá số dòng.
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

    /// Những dòng đã nằm sẵn trong bộ nhớ.
    pub fn listed(&self) -> &[Scope] {
        match self {
            Self::Listed(rows) => rows,
            Self::Read(_) => &[],
        }
    }

    /// Số vòng sẽ chạy khi người dùng muốn `wanted` vòng, `None` là mỗi dòng một vòng.
    pub fn laps(&self, wanted: Option<u32>, beyond: Beyond) -> u32 {
        let rows = self.len();
        let laps = wanted.unwrap_or(rows.max(1));
        match beyond {
            Beyond::Stop if rows > 0 => laps.min(rows),
            _ => laps,
        }
    }

    /// Dòng của vòng `iteration`, tính từ 0. Không có dữ liệu thì là một dòng trống.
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
