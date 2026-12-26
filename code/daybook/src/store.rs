//! The store: a page in memory, a log, and sorted files on shelves.
use crate::line::Line;
use crate::list::List;
use crate::log::Log;
use crate::merge::{Lines, Merge};
use crate::page::Page;
use crate::table::{Table, Writer};
use std::fs::{self, File};
use std::io::{Error, Result};
use std::path::{Path, PathBuf};
use std::rc::Rc;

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
    /// So many files on the top shelf are merged.
    pub top_files: usize,
    /// So many bytes fit on shelf 1; each shelf below holds ten times more.
    pub shelf_size: u64,
    /// Merged files are cut at this size.
    pub file_size: u64,
    /// For trying things out: throw away every "gone" at once.
    pub careless: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            wait: true,
            page_size: 1 << 20,
            power_off_at: None,
            block_size: 4096,
            boxes_per_key: 10,
            top_files: 4,
            shelf_size: 4 << 20,
            file_size: 1 << 20,
            careless: false,
        }
    }
}

/// How many bytes went where.
#[derive(Default, Clone, Copy)]
pub struct Count {
    pub given: u64,
    pub log: u64,
    pub files: u64,
    pub merged: u64,
}

pub struct Store {
    page: Page,
    log: Log,
    last: u64, // the number of the last line
    options: Options,
    dir: PathBuf,
    _lock: File, // as long as we have it, nobody else can open the shop
    log_id: u64,
    next: u64,                    // the next free file number
    shelves: Vec<Vec<Rc<Table>>>, // on shelf 0 the newest is first
    views: Vec<u64>,              // the old views that somebody still uses
    steps: u32,
    pub count: Count,
}

const SHELVES: usize = 7;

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
        let known =
            |id| id == list.log || list.files.iter().any(|file| file.1 == id);
        remove_strangers(dir, known)?;
        let mut shelves = vec![vec![]; SHELVES];
        for (shelf, id) in &list.files {
            shelves[*shelf].push(Rc::new(Table::open(dir, *id)?));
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
            shelves,
            views: vec![],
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
        self.get_at(key, u64::MAX)
    }

    /// What was true right after line `view` had been written?
    pub fn get_at(&self, key: &[u8], view: u64) -> Result<Option<Vec<u8>>> {
        if let Some(line) = self.page.get(key, view) {
            return Ok(line.value);
        }
        for shelf in &self.shelves {
            for file in shelf {
                if file.first.as_slice() <= key
                    && key <= file.last.as_slice()
                    && let Some(line) = file.get(key, view)?
                {
                    return Ok(line.value);
                }
            }
        }
        Ok(None)
    }

    /// From now on, this moment can be asked for.
    pub fn view(&mut self) -> u64 {
        self.views.push(self.last);
        self.last
    }

    /// Nobody needs this view any more.
    pub fn close_view(&mut self, view: u64) {
        if let Some(i) = self.views.iter().position(|&v| v == view) {
            self.views.swap_remove(i);
        }
    }

    /// Everything from `key` on, in order, as it was at `view`.
    pub fn range<'a>(
        &'a self,
        key: &'a [u8],
        view: u64,
    ) -> impl Iterator<Item = Result<(Vec<u8>, Vec<u8>)>> + 'a {
        let mut rows: Vec<Lines> = vec![];
        rows.push(Box::new(self.page.lines_from(key).cloned().map(Ok)));
        for file in &self.shelves[0] {
            rows.push(Box::new(file.lines(key)));
        }
        for shelf in &self.shelves[1..] {
            rows.push(Box::new(
                shelf
                    .iter()
                    .filter(|f| f.last.as_slice() >= key)
                    .flat_map(|f| f.lines(key)),
            ));
        }
        let mut done = None; // the key that has been answered
        Merge::new(rows).filter_map(move |line| {
            let line = match line {
                Ok(line) => line,
                Err(e) => return Some(Err(e)),
            };
            if line.number > view || done.as_ref() == Some(&line.key) {
                return None;
            }
            done = Some(line.key.clone());
            Some(Ok((line.key, line.value?)))
        })
    }

    /// The page in memory, for looking at.
    pub fn page(&self) -> &Page {
        &self.page
    }

    /// The shelves, for looking at.
    pub fn shelves(&self) -> &[Vec<Rc<Table>>] {
        &self.shelves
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
        self.shelves[0].insert(0, Rc::new(table));
        self.save_list()?;
        self.step()?;
        fs::remove_file(old)?;
        self.page = Page::default();
        self.tidy()
    }

    fn writer(&self, id: u64) -> Result<Writer> {
        let o = &self.options;
        Writer::new(&self.dir, id, o.block_size, o.boxes_per_key)
    }

    fn save_list(&self) -> Result<()> {
        let mut files = vec![];
        for (n, shelf) in self.shelves.iter().enumerate() {
            files.extend(shelf.iter().map(|file| (n, file.id)));
        }
        let list = List {
            log: self.log_id,
            next: self.next,
            last: self.last,
            files,
        };
        list.save(&self.dir)
    }

    /// Merges until no shelf is too full.
    fn tidy(&mut self) -> Result<()> {
        loop {
            if self.shelves[0].len() >= self.options.top_files {
                self.merge(0, self.shelves[0].clone())?;
                continue;
            }
            let Some(n) = self.full_shelf() else {
                return Ok(());
            };
            // the file that has stood there the longest goes down
            let oldest = self.shelves[n].iter().min_by_key(|f| f.id);
            let file = oldest.unwrap().clone();
            self.merge(n, vec![file])?;
        }
    }

    /// The first shelf with more bytes on it than it has room for.
    fn full_shelf(&self) -> Option<usize> {
        let mut room = self.options.shelf_size;
        for (n, shelf) in self.shelves.iter().enumerate().skip(1) {
            let size: u64 = shelf.iter().map(|file| file.size).sum();
            if size > room && n + 1 < SHELVES {
                return Some(n);
            }
            room = room.saturating_mul(10);
        }
        None
    }

    /// Merges these files of shelf `n` into the shelf below.
    fn merge(&mut self, n: usize, upper: Vec<Rc<Table>>) -> Result<()> {
        let first = upper.iter().map(|f| f.first.clone()).min().unwrap();
        let last = upper.iter().map(|f| f.last.clone()).max().unwrap();
        // the files below that have something about the same things
        let (lower, stay): (Vec<_>, Vec<_>) = self.shelves[n + 1]
            .iter()
            .cloned()
            .partition(|f| f.last >= first && f.first <= last);

        let new = self.merged(n, &upper, &lower)?;
        self.step()?;
        let gone = |f: &Rc<Table>| upper.iter().any(|u| u.id == f.id);
        self.shelves[n].retain(|f| !gone(f));
        self.shelves[n + 1] = stay;
        self.shelves[n + 1].extend(new);
        self.shelves[n + 1].sort_by(|a, b| a.first.cmp(&b.first));
        self.save_list()?;
        self.step()?;
        for file in upper.iter().chain(&lower) {
            fs::remove_file(&file.path)?;
        }
        Ok(())
    }

    /// Writes the new files. The old ones are still there.
    fn merged(
        &mut self,
        n: usize,
        upper: &[Rc<Table>],
        lower: &[Rc<Table>],
    ) -> Result<Vec<Rc<Table>>> {
        let files = upper.iter().chain(lower);
        let rows = files.map(|f| Box::new(f.lines(b"")) as Lines).collect();
        let (mut new, mut writer) = (vec![], None::<Writer>);
        let mut above = None::<Line>; // the line before this one
        for line in Merge::new(rows) {
            let line = line?;
            let same = above.as_ref().is_some_and(|a| a.key == line.key);
            if same && !self.needed(above.as_ref(), &line) {
                continue; // we have had a newer line about this
            }
            above = Some(line.clone());
            if line.value.is_none() && self.may_go(n + 1, &line) {
                continue;
            }
            // a full file is closed, but never between two lines about
            // the same thing
            let full = |w: &mut Writer| w.size >= self.options.file_size;
            if !same && let Some(w) = writer.take_if(full) {
                new.push(Rc::new(w.finish()?));
                self.step()?;
            }
            if writer.is_none() {
                writer = Some(self.writer(self.next)?);
                self.next += 1;
            }
            writer.as_mut().unwrap().add(&line)?;
        }
        if let Some(w) = writer {
            new.push(Rc::new(w.finish()?));
        }
        self.count.merged += new.iter().map(|f| f.size).sum::<u64>();
        Ok(new)
    }

    /// Does somebody still need `line`, although `above` is newer?
    fn needed(&self, above: Option<&Line>, line: &Line) -> bool {
        let newer = above.map_or(u64::MAX, |a| a.number);
        self.views.iter().any(|&v| line.number <= v && v < newer)
    }

    /// May this "gone" be thrown away, when it arrives on shelf `n`?
    /// Only if no shelf below can have something older about the key,
    /// and if no view looks at a time before it.
    fn may_go(&self, n: usize, line: &Line) -> bool {
        let below = self.shelves[n + 1..].iter().flatten();
        let mut below = below.filter(|f| f.first <= line.key);
        self.options.careless
            || !below.any(|f| line.key <= f.last)
                && !self.views.iter().any(|&v| v < line.number)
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
