//! The page in memory: the newest lines, always in order.
use crate::line::Line;
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Page {
    lines: BTreeMap<Vec<u8>, Line>,
    pub size: usize,
}

impl Page {
    pub fn put(&mut self, line: Line) {
        self.size += line.key.len() + 16;
        self.size += line.value.as_ref().map_or(0, |v| v.len());
        self.lines.insert(line.key.clone(), line);
    }

    pub fn get(&self, key: &[u8]) -> Option<Line> {
        self.lines.get(key).cloned()
    }

    pub fn lines(&self) -> impl Iterator<Item = &Line> {
        self.lines.values()
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
}
