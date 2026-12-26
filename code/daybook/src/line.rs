//! One line of the notebook, and how it looks as bytes.

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub number: u64,
    pub key: Vec<u8>,
    pub value: Option<Vec<u8>>, // None means "gone"
}
