//! A checksum, CRC-32: four bytes that change when anything changes.

const fn make_table() -> [u32; 256] {
    let mut table = [0; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut bit = 0;
        while bit < 8 {
            c = if c & 1 == 1 {
                0xedb8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
            bit += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
}

static TABLE: [u32; 256] = make_table();

pub fn sum(bytes: &[u8]) -> u32 {
    let mut c = !0;
    for &b in bytes {
        c = TABLE[((c ^ b as u32) & 255) as usize] ^ (c >> 8);
    }
    !c
}

#[test]
fn the_well_known_example() {
    assert_eq!(sum(b"123456789"), 0xcbf4_3926);
}
