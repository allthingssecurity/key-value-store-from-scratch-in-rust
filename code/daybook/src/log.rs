//! The log: every line goes to the disk before it goes onto the page.
use crate::line::{Line, read_all, take, take_u32};
use crate::sum::sum;
use std::fs::{File, OpenOptions};
use std::io::{Read, Result, Write};
use std::path::Path;

pub struct Log {
    file: File,
}

impl Log {
    /// Opens the log and gives back the lines that are in it.
    /// A last entry that was not finished is cut off.
    pub fn open(path: &Path) -> Result<(Log, Vec<Line>)> {
        let mut file = OpenOptions::new()
            .create(true)
            .read(true)
            .append(true)
            .open(path)?;
        let mut bytes = vec![];
        file.read_to_end(&mut bytes)?;
        let (mut lines, mut good, mut rest) = (vec![], 0, &bytes[..]);
        while let Some(mut entry) = read_entry(&mut rest) {
            lines.append(&mut entry);
            good = bytes.len() - rest.len();
        }
        if good < bytes.len() {
            file.set_len(good as u64)?;
            file.sync_all()?;
        }
        Ok((Log { file }, lines))
    }

    /// Writes these lines as one entry: all of them, or none.
    pub fn add(&mut self, lines: &[Line], wait: bool) -> Result<usize> {
        let mut body = vec![];
        for line in lines {
            line.write(&mut body);
        }
        let mut entry = vec![];
        entry.extend(sum(&body).to_le_bytes());
        entry.extend((body.len() as u32).to_le_bytes());
        entry.extend(body);
        self.file.write_all(&entry)?;
        if wait {
            self.file.sync_data()?;
        }
        Ok(entry.len())
    }
}

/// One entry from the front, if it is whole and its sum is right.
fn read_entry(bytes: &mut &[u8]) -> Option<Vec<Line>> {
    let wanted = take_u32(bytes)?;
    let len = take_u32(bytes)?;
    let body = take(bytes, len as usize)?;
    if body.is_empty() || sum(body) != wanted {
        return None;
    }
    read_all(body)
}
