//! A sorted file. It is written once, and never changed again.
use crate::line::{Line, read_all};
use crate::sum::sum;
use std::fs::File;
use std::io::{Error, Result, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// How often we went to the disk for a question, and for how many bytes.
pub static READS: AtomicU64 = AtomicU64::new(0);
pub static BYTES: AtomicU64 = AtomicU64::new(0);

pub struct Table {
    pub id: u64,
    pub path: PathBuf,
    pub size: u64,
}

pub fn path(dir: &Path, id: u64) -> PathBuf {
    dir.join(format!("{id:06}.sorted"))
}

impl Table {
    /// Writes all lines, which must come in order, and then their sum.
    pub fn write<'a>(
        dir: &Path,
        id: u64,
        lines: impl Iterator<Item = &'a Line>,
    ) -> Result<Table> {
        let mut bytes = vec![];
        for line in lines {
            line.write(&mut bytes);
        }
        let check = sum(&bytes);
        bytes.extend(check.to_le_bytes());
        let mut file = File::create(path(dir, id))?;
        file.write_all(&bytes)?;
        file.sync_data()?;
        Table::open(dir, id)
    }

    pub fn open(dir: &Path, id: u64) -> Result<Table> {
        let path = path(dir, id);
        let size = std::fs::metadata(&path)?.len();
        Ok(Table { id, path, size })
    }

    pub fn lines(&self) -> Result<Vec<Line>> {
        let bytes = std::fs::read(&self.path)?;
        READS.fetch_add(1, Relaxed);
        BYTES.fetch_add(bytes.len() as u64, Relaxed);
        let (body, check) = bytes
            .split_last_chunk::<4>()
            .ok_or_else(|| self.damaged())?;
        if sum(body) != u32::from_le_bytes(*check) {
            return Err(self.damaged());
        }
        read_all(body).ok_or_else(|| self.damaged())
    }

    /// The line about `key`, if this file has one.
    pub fn get(&self, key: &[u8]) -> Result<Option<Line>> {
        Ok(self.lines()?.into_iter().find(|line| line.key == key))
    }

    fn damaged(&self) -> Error {
        Error::other(format!("{} is damaged", self.path.display()))
    }
}
