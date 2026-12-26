//! The filter: is this key surely not in the file?

/// How many boxes are ticked for each key.
const TICKS: u64 = 7;

#[derive(Default)]
pub struct Filter {
    boxes: Vec<u8>, // eight boxes in a byte
}

impl Filter {
    /// A filter with room for so many keys.
    pub fn new(keys: usize, boxes_per_key: usize) -> Filter {
        let boxes = vec![0; (keys * boxes_per_key).div_ceil(8)];
        Filter { boxes }
    }

    pub fn from_bytes(boxes: Vec<u8>) -> Filter {
        Filter { boxes }
    }

    pub fn bytes(&self) -> &[u8] {
        &self.boxes
    }

    /// The seven boxes that belong to this key.
    fn places(&self, key: &[u8]) -> impl Iterator<Item = u64> + use<> {
        let count = self.boxes.len() as u64 * 8;
        let print = print(key);
        let (start, stride) = (print & 0xffff_ffff, print >> 32 | 1);
        (0..TICKS).map(move |i| (start + i * stride) % count)
    }

    pub fn tick(&mut self, key: &[u8]) {
        if !self.boxes.is_empty() {
            for place in self.places(key) {
                self.boxes[place as usize / 8] |= 1 << (place % 8);
            }
        }
    }

    /// `false` means: surely not. `true` means: perhaps.
    pub fn perhaps(&self, key: &[u8]) -> bool {
        self.boxes.is_empty()
            || self.places(key).all(|place| {
                self.boxes[place as usize / 8] >> (place % 8) & 1 == 1
            })
    }
}

/// Kneads a key into one large number.
fn print(key: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in key {
        h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
    }
    h ^= h >> 32;
    h = h.wrapping_mul(0xd6e8_feb8_6659_fd93);
    h ^ (h >> 32)
}

#[test]
fn never_wrongly_no() {
    let key = |i: u32| format!("item {i}").into_bytes();
    let mut filter = Filter::new(1000, 10);
    (0..1000).for_each(|i| filter.tick(&key(i)));
    assert!((0..1000).all(|i| filter.perhaps(&key(i))));
    let wrong = (1000..11_000).filter(|&i| filter.perhaps(&key(i))).count();
    assert!(wrong < 200, "{wrong} of 10,000");
}
