//! The store: a page in memory, a log, and sorted files on shelves.
use crate::line::Line;
use crate::log::Log;
use crate::page::Page;
use std::io::Result;
use std::path::Path;

#[derive(Clone)]
pub struct Options {
    /// Wait for the disk after each write?
    pub wait: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options { wait: true }
    }
}

pub struct Store {
    page: Page,
    log: Log,
    last: u64, // the number of the last line
    options: Options,
}

impl Store {
    pub fn open(dir: &Path, options: Options) -> Result<Store> {
        std::fs::create_dir_all(dir)?;
        let (log, lines) = Log::open(&dir.join("000001.log"))?;
        let last = lines.last().map_or(0, |line| line.number);
        let mut page = Page::default();
        for line in lines {
            page.put(line);
        }
        Ok(Store {
            page,
            log,
            last,
            options,
        })
    }

    /// Writes several changes as one: all of them, or none.
    pub fn write(&mut self, changes: Vec<Change>) -> Result<()> {
        let mut lines = vec![];
        for (key, value) in changes {
            let number = self.last + 1 + lines.len() as u64;
            lines.push(Line { number, key, value });
        }
        self.log.add(&lines, self.options.wait)?;
        for line in lines {
            self.last = line.number;
            self.page.put(line);
        }
        Ok(())
    }

    pub fn put(&mut self, key: &[u8], value: &[u8]) -> Result<()> {
        self.write(vec![(key.to_vec(), Some(value.to_vec()))])
    }

    pub fn delete(&mut self, key: &[u8]) -> Result<()> {
        self.write(vec![(key.to_vec(), None)])
    }

    pub fn get(&self, key: &[u8]) -> Option<Vec<u8>> {
        self.page.get(key)?.value
    }

    /// The page in memory, for looking at.
    pub fn page(&self) -> &Page {
        &self.page
    }
}

/// A key and its new value, or `None` for "gone".
pub type Change = (Vec<u8>, Option<Vec<u8>>);
