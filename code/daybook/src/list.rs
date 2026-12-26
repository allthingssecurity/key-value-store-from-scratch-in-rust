//! The list: which files belong to the shop.
use crate::sum::sum;
use std::fs::{self, File};
use std::io::{Error, ErrorKind, Result, Write};
use std::path::Path;

#[derive(Default, Debug, Clone, PartialEq)]
pub struct List {
    pub log: u64,
    pub next: u64,                // the next free file number
    pub last: u64, // the number of the last line in the sorted files
    pub files: Vec<(usize, u64)>, // shelf and file, newest first
}

impl List {
    pub fn load(dir: &Path) -> Result<Option<List>> {
        let text = match fs::read_to_string(dir.join("LIST")) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            other => other?,
        };
        let list = List::parse(&text);
        Ok(Some(list.ok_or_else(|| Error::other("LIST is damaged"))?))
    }

    fn parse(text: &str) -> Option<List> {
        let (body, check) = text.trim_end().rsplit_once("sum ")?;
        if check != format!("{:08x}", sum(body.as_bytes())) {
            return None;
        }
        let mut list = List::default();
        for line in body.lines() {
            let words: Vec<&str> = line.split(' ').collect();
            let number = |i: usize| words.get(i)?.parse::<u64>().ok();
            match words[0] {
                "log" => list.log = number(1)?,
                "next" => list.next = number(1)?,
                "last" => list.last = number(1)?,
                "shelf" => list.files.push((number(1)? as usize, number(3)?)),
                _ => return None,
            }
        }
        Some(list)
    }

    fn text(&self) -> String {
        let mut s = format!(
            "log {}\nnext {}\nlast {}\n",
            self.log, self.next, self.last
        );
        for (shelf, id) in &self.files {
            s += &format!("shelf {shelf} file {id}\n");
        }
        let check = sum(s.as_bytes());
        s + &format!("sum {check:08x}\n")
    }

    /// Writes a new list beside the old one, then swaps their names.
    pub fn save(&self, dir: &Path) -> Result<()> {
        let new = dir.join("LIST.new");
        let mut file = File::create(&new)?;
        file.write_all(self.text().as_bytes())?;
        file.sync_all()?;
        fs::rename(new, dir.join("LIST"))?;
        File::open(dir)?.sync_all()
    }
}
