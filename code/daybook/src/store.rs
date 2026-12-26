//! The store: a page in memory, a log, and sorted files on shelves.
use crate::line::Line;
use crate::list::List;
use crate::log::Log;
use crate::page::Page;
use crate::table::{Table, Writer};
use std::fs::{self, File};
use std::io::{Error, Result};
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub struct Options {
    /// Wait for the disk after each write?
    pub wait: bool,
    /// When the page has so many bytes, it becomes a sorted file.
    pub page_size: usize,
    /// For trying things out: the power goes off at this step.
    pub power_off_at: Option<u32>,
    /// A block is closed when it has so many bytes.
    pub block_size: usize,
    /// The size of the filter.
    pub boxes_per_key: usize,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            wait: true,
            page_size: 1 << 20,
            power_off_at: None,
            block_size: 4096,
            boxes_per_key: 10,
        }
    }
}

/// How many bytes went where.
#[derive(Default, Clone, Copy)]
pub struct Count {
    pub given: u64,
    pub log: u64,
    pub files: u64,
}

pub struct Store {
    page: Page,
    log: Log,
    last: u64, // the number of the last line
    options: Options,
    dir: PathBuf,
    _lock: File, // as long as we have it, nobody else can open the shop
    log_id: u64,
    next: u64,         // the next free file number
    files: Vec<Table>, // newest first
    steps: u32,
    pub count: Count,
}

impl Store {
    pub fn open(dir: &Path, options: Options) -> Result<Store> {
        fs::create_dir_all(dir)?;
        let lock = File::create(dir.join("LOCK"))?;
        if lock.try_lock().is_err() {
            return Err(Error::other("this shop is open already"));
        }
        let empty = List {
            log: 1,
            next: 2,
            ..List::default()
        };
        let list = List::load(dir)?.unwrap_or(empty);
        let known = |id| id == list.log || list.files.contains(&id);
        remove_strangers(dir, known)?;
        let mut files = vec![];
        for id in &list.files {
            files.push(Table::open(dir, *id)?);
        }
        let (log, lines) = Log::open(&log_path(dir, list.log))?;
        File::open(dir)?.sync_all()?;
        let mut last = list.last;
        let mut page = Page::default();
        for line in lines {
            last = line.number;
            page.put(line);
        }
        Ok(Store {
            page,
            log,
            last,
            options,
            dir: dir.to_path_buf(),
            _lock: lock,
            log_id: list.log,
            next: list.next,
            files,
            steps: 0,
            count: Count::default(),
        })
    }

    /// Writes several changes as one: all of them, or none.
    pub fn write(&mut self, changes: Vec<Change>) -> Result<()> {
        if changes.is_empty() {
            return Ok(());
        }
        let mut lines = vec![];
        for (key, value) in changes {
            let number = self.last + 1 + lines.len() as u64;
            lines.push(Line { number, key, value });
        }
        let bytes = self.log.add(&lines, self.options.wait)?;
        self.count.log += bytes as u64;
        for line in lines {
            self.last = line.number;
            let value = line.value.as_ref().map_or(0, |v| v.len());
            self.count.given += (line.key.len() + value) as u64;
            self.page.put(line);
        }
        if self.page.size >= self.options.page_size {
            self.put_away()?;
        }
        Ok(())
    }

    pub fn put(&mut self, key: &[u8], value: &[u8]) -> Result<()> {
        self.write(vec![(key.to_vec(), Some(value.to_vec()))])
    }

    pub fn delete(&mut self, key: &[u8]) -> Result<()> {
        self.write(vec![(key.to_vec(), None)])
    }

    pub fn get(&self, key: &[u8]) -> Result<Option<Vec<u8>>> {
        if let Some(line) = self.page.get(key) {
            return Ok(line.value);
        }
        for file in &self.files {
            if let Some(line) = file.get(key)? {
                return Ok(line.value);
            }
        }
        Ok(None)
    }

    /// The page in memory, for looking at.
    pub fn page(&self) -> &Page {
        &self.page
    }

    /// The sorted files, for looking at.
    pub fn files(&self) -> &[Table] {
        &self.files
    }

    /// Between two steps the power may go off, if we have asked for it.
    fn step(&mut self) -> Result<()> {
        self.steps += 1;
        if self.options.power_off_at == Some(self.steps) {
            return Err(Error::other("the power went off"));
        }
        Ok(())
    }

    /// The page becomes a sorted file, and we begin a new page and log.
    pub fn put_away(&mut self) -> Result<()> {
        if self.page.is_empty() {
            return Ok(());
        }
        let id = self.next;
        self.next += 2;
        self.step()?;
        let mut writer = self.writer(id)?;
        for line in self.page.lines() {
            writer.add(line)?;
        }
        let table = writer.finish()?;
        self.count.files += table.size;
        self.step()?;
        let old = log_path(&self.dir, self.log_id);
        self.log_id = id + 1;
        (self.log, _) = Log::open(&log_path(&self.dir, self.log_id))?;
        self.step()?;
        self.files.insert(0, table);
        self.save_list()?;
        self.step()?;
        fs::remove_file(old)?;
        self.page = Page::default();
        Ok(())
    }

    fn writer(&self, id: u64) -> Result<Writer> {
        let o = &self.options;
        Writer::new(&self.dir, id, o.block_size, o.boxes_per_key)
    }

    fn save_list(&self) -> Result<()> {
        let files = self.files.iter().map(|file| file.id).collect();
        let list = List {
            log: self.log_id,
            next: self.next,
            last: self.last,
            files,
        };
        list.save(&self.dir)
    }
}

/// A key and its new value, or `None` for "gone".
pub type Change = (Vec<u8>, Option<Vec<u8>>);

fn log_path(dir: &Path, id: u64) -> PathBuf {
    dir.join(format!("{id:06}.log"))
}

/// Removes files that no list knows: something was interrupted there.
fn remove_strangers(dir: &Path, known: impl Fn(u64) -> bool) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        let ours = path.extension().is_some_and(|e| e == "log")
            || path.extension().is_some_and(|e| e == "sorted");
        let stem = path.file_stem().and_then(|s| s.to_str());
        let id = stem.and_then(|s| s.parse().ok());
        if ours
            && let Some(id) = id
            && !known(id)
        {
            fs::remove_file(path)?;
        }
    }
    Ok(())
}
