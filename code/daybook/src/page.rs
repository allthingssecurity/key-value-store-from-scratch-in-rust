//! The page in memory: the newest lines, always in order.
use crate::line::Line;
use std::cmp::Reverse;
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Page {
    lines: BTreeMap<(Vec<u8>, Reverse<u64>), Line>,
    pub size: usize,
}

impl Page {
    pub fn put(&mut self, line: Line) {
        self.size += line.key.len() + 16;
        self.size += line.value.as_ref().map_or(0, |v| v.len());
        let place = (line.key.clone(), Reverse(line.number));
        self.lines.insert(place, line);
    }

    /// The newest line about `key` whose number is not above `view`.
    pub fn get(&self, key: &[u8], view: u64) -> Option<Line> {
        let from = (key.to_vec(), Reverse(view));
        let (_, line) = self.lines.range(from..).next()?;
        (line.key == key).then(|| line.clone())
    }

    pub fn lines(&self) -> impl Iterator<Item = &Line> {
        self.lines.values()
    }

    pub fn lines_from(&self, key: &[u8]) -> impl Iterator<Item = &Line> {
        let from = (key.to_vec(), Reverse(u64::MAX));
        self.lines.range(from..).map(|(_, line)| line)
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
}
