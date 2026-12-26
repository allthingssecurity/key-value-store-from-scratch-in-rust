//! Several sorted rows of lines become one.
use crate::line::Line;
use std::io::Result;
use std::iter::Peekable;

pub type Lines<'a> = Box<dyn Iterator<Item = Result<Line>> + 'a>;

pub struct Merge<'a> {
    rows: Vec<Peekable<Lines<'a>>>,
}

impl<'a> Merge<'a> {
    pub fn new(rows: Vec<Lines<'a>>) -> Merge<'a> {
        Merge {
            rows: rows.into_iter().map(|row| row.peekable()).collect(),
        }
    }
}

impl Iterator for Merge<'_> {
    type Item = Result<Line>;

    /// Looks at the first line of each row and takes the smallest key.
    /// If two are about the same thing, the newer line comes first.
    fn next(&mut self) -> Option<Result<Line>> {
        let mut best: Option<(usize, &Line)> = None;
        let mut broken = None;
        for (i, row) in self.rows.iter_mut().enumerate() {
            match row.peek() {
                None => {}
                Some(Err(_)) => broken = Some(i),
                Some(Ok(line)) => {
                    let first = best.is_none_or(|(_, b)| {
                        line.key < b.key
                            || line.key == b.key && line.number > b.number
                    });
                    if first {
                        best = Some((i, line));
                    }
                }
            }
        }
        let i = broken.or(best.map(|(i, _)| i))?;
        self.rows[i].next()
    }
}
