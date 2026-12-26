//! One line of the notebook, and how it looks as bytes.

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub number: u64,
    pub key: Vec<u8>,
    pub value: Option<Vec<u8>>, // None means "gone"
}

const GONE: u32 = u32::MAX;

impl Line {
    /// Puts the line at the end of `out`.
    pub fn write(&self, out: &mut Vec<u8>) {
        out.extend(self.number.to_le_bytes());
        out.extend((self.key.len() as u32).to_le_bytes());
        match &self.value {
            Some(value) => out.extend((value.len() as u32).to_le_bytes()),
            None => out.extend(GONE.to_le_bytes()),
        }
        out.extend(&self.key);
        out.extend(self.value.iter().flatten());
    }

    /// Takes one line from the front of `bytes`.
    pub fn read(bytes: &mut &[u8]) -> Option<Line> {
        let number = u64::from_le_bytes(take(bytes, 8)?.try_into().ok()?);
        let key_len = take_u32(bytes)?;
        let value_len = take_u32(bytes)?;
        let key = take(bytes, key_len as usize)?.to_vec();
        let value = match value_len {
            GONE => None,
            n => Some(take(bytes, n as usize)?.to_vec()),
        };
        Some(Line { number, key, value })
    }
}

/// Cuts `n` bytes off the front, if there are so many.
pub fn take<'a>(bytes: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
    let (front, rest) = bytes.split_at_checked(n)?;
    *bytes = rest;
    Some(front)
}

pub fn take_u32(bytes: &mut &[u8]) -> Option<u32> {
    Some(u32::from_le_bytes(take(bytes, 4)?.try_into().ok()?))
}

/// All lines that stand one after the other in `bytes`.
pub fn read_all(mut bytes: &[u8]) -> Option<Vec<Line>> {
    let mut lines = vec![];
    while !bytes.is_empty() {
        lines.push(Line::read(&mut bytes)?);
    }
    Some(lines)
}
