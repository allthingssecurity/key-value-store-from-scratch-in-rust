//! A sorted file. It is written once, and never changed again.
use crate::filter::Filter;
use crate::line::{Line, read_all, take_u32};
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
    filter: Filter,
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
        // the foot: where the index begins, where the filter begins,
        // and the sum of both
        let mut foot = [0; 20];
        let end = size.checked_sub(20).ok_or_else(bad)?;
        file.read_exact_at(&mut foot, end)?;
        let number =
            |i: usize| u64::from_le_bytes(foot[i..i + 8].try_into().unwrap());
        let (start, middle) = (number(0), number(8));
        if start > middle || middle > end {
            return Err(bad());
        }
        let mut bytes = vec![0; (end - start) as usize];
        file.read_exact_at(&mut bytes, start)?;
        if Some(sum(&bytes)) != take_u32(&mut &foot[16..]) {
            return Err(bad());
        }
        let filter = bytes.split_off((middle - start) as usize);
        let filter = Filter::from_bytes(filter);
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
            filter,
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

    /// The newest line about `key` whose number is not above `view`.
    pub fn get(&self, key: &[u8], view: u64) -> Result<Option<Line>> {
        if !self.filter.perhaps(key) {
            return Ok(None);
        }
        for i in self.block_for(key)..self.index.len() {
            for line in self.block(i)? {
                if line.key.as_slice() > key {
                    return Ok(None);
                }
                if line.key == key && line.number <= view {
                    return Ok(Some(line));
                }
            }
        }
        Ok(None)
    }

    /// All lines from `key` on, block after block.
    pub fn lines(&self, key: &[u8]) -> impl Iterator<Item = Result<Line>> {
        let (from, key) = (self.block_for(key), key.to_vec());
        (from..self.index.len())
            .flat_map(|i| match self.block(i) {
                Ok(lines) => lines.into_iter().map(Ok).collect(),
                Err(e) => vec![Err(e)],
            })
            .skip_while(move |l| l.as_ref().is_ok_and(|l| l.key < key))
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
    keys: Vec<Vec<u8>>,
    boxes_per_key: usize,
}

impl Writer {
    pub fn new(
        dir: &Path,
        id: u64,
        block_size: usize,
        boxes_per_key: usize,
    ) -> Result<Writer> {
        Ok(Writer {
            dir: dir.to_path_buf(),
            id,
            file: BufWriter::new(File::create(path(dir, id))?),
            size: 0,
            block: vec![],
            block_size,
            index: vec![],
            last: vec![],
            keys: vec![],
            boxes_per_key,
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
        self.keys.push(line.key.clone());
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

    /// The last block, the index, the filter and the foot.
    pub fn finish(mut self) -> Result<Table> {
        self.end_block()?;
        let mut filter = Filter::new(self.keys.len(), self.boxes_per_key);
        for key in &self.keys {
            filter.tick(key);
        }
        let middle = self.size + self.index.len() as u64;
        let mut end = self.index;
        end.extend(filter.bytes());
        self.file.write_all(&end)?;
        self.file.write_all(&self.size.to_le_bytes())?;
        self.file.write_all(&middle.to_le_bytes())?;
        self.file.write_all(&sum(&end).to_le_bytes())?;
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
