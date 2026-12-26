//! A sorted file. It is written once, and never changed again.
use crate::line::{Line, read_all, take, take_u32};
use crate::sum::sum;
use std::fs::File;
use std::io::{BufWriter, Error, Result, Write};
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// How often we went to the disk for a question, and for how many bytes.
pub static READS: AtomicU64 = AtomicU64::new(0);
pub static BYTES: AtomicU64 = AtomicU64::new(0);

/// One entry of the index: the last key of a block, and where it lies.
struct Place {
    last: Vec<u8>,
    start: u64,
    len: u32,
}

pub struct Table {
    pub id: u64,
    pub path: PathBuf,
    pub size: u64,
    pub first: Vec<u8>,
    pub last: Vec<u8>,
    file: File,
    index: Vec<Place>,
}

pub fn path(dir: &Path, id: u64) -> PathBuf {
    dir.join(format!("{id:06}.sorted"))
}

fn damaged(path: &Path) -> Error {
    Error::other(format!("{} is damaged", path.display()))
}

impl Table {
    /// Reads the foot and the index, but none of the blocks.
    pub fn open(dir: &Path, id: u64) -> Result<Table> {
        let path = path(dir, id);
        let file = File::open(&path)?;
        let size = file.metadata()?.len();
        let bad = || damaged(&path);
        // the foot: where the index begins, and the sum of the index
        let mut foot = [0; 12];
        let end = size.checked_sub(12).ok_or_else(bad)?;
        file.read_exact_at(&mut foot, end)?;
        let mut rest = &foot[..];
        let start = u64::from_le_bytes(
            take(&mut rest, 8).ok_or_else(bad)?.try_into().unwrap(),
        );
        let len = end.checked_sub(start).ok_or_else(bad)?;
        let mut bytes = vec![0; len as usize];
        file.read_exact_at(&mut bytes, start)?;
        if Some(sum(&bytes)) != take_u32(&mut rest) {
            return Err(bad());
        }
        // the index is a row of lines too: number = start, value = length
        let mut lines = read_all(&bytes).ok_or_else(bad)?.into_iter();
        let first = lines.next().ok_or_else(bad)?.key;
        let mut index = vec![];
        for line in lines {
            let value = line.value.ok_or_else(bad)?;
            let len = take_u32(&mut &value[..]).ok_or_else(bad)?;
            index.push(Place {
                last: line.key,
                start: line.number,
                len,
            });
        }
        let last = index.last().ok_or_else(bad)?.last.clone();
        Ok(Table {
            id,
            path,
            size,
            first,
            last,
            file,
            index,
        })
    }

    /// Reads one block and checks it.
    fn block(&self, i: usize) -> Result<Vec<Line>> {
        let place = &self.index[i];
        let mut bytes = vec![0; place.len as usize];
        self.file.read_exact_at(&mut bytes, place.start)?;
        READS.fetch_add(1, Relaxed);
        BYTES.fetch_add(bytes.len() as u64, Relaxed);
        let bad = || damaged(&self.path);
        let (body, check) = bytes.split_last_chunk::<4>().ok_or_else(bad)?;
        if sum(body) != u32::from_le_bytes(*check) {
            return Err(bad());
        }
        read_all(body).ok_or_else(bad)
    }

    /// The first block that can hold `key`.
    fn block_for(&self, key: &[u8]) -> usize {
        self.index
            .partition_point(|place| place.last.as_slice() < key)
    }

    /// The line about `key`, if this file has one.
    pub fn get(&self, key: &[u8]) -> Result<Option<Line>> {
        let i = self.block_for(key);
        if i == self.index.len() {
            return Ok(None);
        }
        Ok(self.block(i)?.into_iter().find(|line| line.key == key))
    }

    pub fn lines(&self) -> Result<Vec<Line>> {
        let mut lines = vec![];
        for i in 0..self.index.len() {
            lines.append(&mut self.block(i)?);
        }
        Ok(lines)
    }
}

/// Writes a sorted file, line by line.
pub struct Writer {
    dir: PathBuf,
    id: u64,
    file: BufWriter<File>,
    pub size: u64,
    block: Vec<u8>,
    block_size: usize,
    index: Vec<u8>,
    last: Vec<u8>,
}

impl Writer {
    pub fn new(dir: &Path, id: u64, block_size: usize) -> Result<Writer> {
        Ok(Writer {
            dir: dir.to_path_buf(),
            id,
            file: BufWriter::new(File::create(path(dir, id))?),
            size: 0,
            block: vec![],
            block_size,
            index: vec![],
            last: vec![],
        })
    }

    /// The next line. The lines must come in order.
    pub fn add(&mut self, line: &Line) -> Result<()> {
        if self.index.is_empty() {
            // the index begins with the first key of the file
            index_line(&line.key, 0, None).write(&mut self.index);
        }
        line.write(&mut self.block);
        self.last.clone_from(&line.key);
        if self.block.len() >= self.block_size {
            self.end_block()?;
        }
        Ok(())
    }

    fn end_block(&mut self) -> Result<()> {
        if self.block.is_empty() {
            return Ok(());
        }
        let check = sum(&self.block);
        self.block.extend(check.to_le_bytes());
        self.file.write_all(&self.block)?;
        let len = self.block.len() as u32;
        index_line(&self.last, self.size, Some(len)).write(&mut self.index);
        self.size += len as u64;
        self.block.clear();
        Ok(())
    }

    /// The last block, the index and the foot. Then we wait for the disk.
    pub fn finish(mut self) -> Result<Table> {
        self.end_block()?;
        self.file.write_all(&self.index)?;
        self.file.write_all(&self.size.to_le_bytes())?;
        self.file.write_all(&sum(&self.index).to_le_bytes())?;
        self.file.into_inner()?.sync_data()?;
        Table::open(&self.dir, self.id)
    }
}

fn index_line(key: &[u8], start: u64, len: Option<u32>) -> Line {
    let value = len.map(|n| n.to_le_bytes().to_vec());
    Line {
        number: start,
        key: key.to_vec(),
        value,
    }
}
