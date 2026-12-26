//! The same work for our store and for RocksDB: first the answers, then
//! the speed. `versus same DIR STEPS SEED`, `versus speed DIR LINES`,
//! `versus wait DIR LINES`.
#![allow(dead_code)]

#[path = "../../daybook/src/dice.rs"]
mod dice;
#[path = "../../daybook/src/filter.rs"]
mod filter;
#[path = "../../daybook/src/line.rs"]
mod line;
#[path = "../../daybook/src/list.rs"]
mod list;
#[path = "../../daybook/src/log.rs"]
mod log;
#[path = "../../daybook/src/merge.rs"]
mod merge;
#[path = "../../daybook/src/page.rs"]
mod page;
mod rocks;
#[path = "../../daybook/src/store.rs"]
mod store;
#[path = "../../daybook/src/sum.rs"]
mod sum;
#[path = "../../daybook/src/table.rs"]
mod table;

use dice::Dice;
use rocks::Rocks;
use std::time::Instant;
use store::{Options, Store};

fn item(i: u64) -> Vec<u8> {
    format!("item{i:012}").into_bytes()
}

/// A hundred bytes that can't be pressed together.
fn value(i: u64) -> Vec<u8> {
    let mut dice = Dice::new(i);
    (0..100).map(|_| dice.below(256) as u8).collect()
}

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let [what, dir, n, rest @ ..] = &words[..] else {
        return println!(
            "same DIR STEPS SEED, speed DIR LINES, wait DIR LINES"
        );
    };
    let n = n.parse().expect("a number");
    let ours = format!("{dir}/ours");
    let theirs = format!("{dir}/rocks");
    if std::path::Path::new(&ours).exists() {
        return println!("{dir} has been used; please give a new folder");
    }
    std::fs::create_dir_all(dir).unwrap();
    match what.as_str() {
        "same" => same(&ours, &theirs, n, rest[0].parse().unwrap()),
        "speed" => {
            speed_ours(&ours, n);
            speed_theirs(&theirs, n);
        }
        "wait" => wait(&ours, &theirs, n),
        _ => println!("same, speed or wait"),
    }
}

fn same(ours: &str, theirs: &str, steps: u64, seed: u64) {
    let options = Options {
        wait: false,
        page_size: 20_000,
        shelf_size: 100_000,
        file_size: 20_000,
        ..Options::default()
    };
    let sizes = Some((65_536, 262_144, 65_536));
    let mut a = Store::open(ours.as_ref(), options.clone()).unwrap();
    let b = Rocks::open(theirs, false, sizes);
    let (mut dice, mut done) = (Dice::new(seed), [0; 5]);
    for i in 0..steps {
        let key = item(dice.below(10_000));
        let what = match dice.below(1000) {
            0..450 => {
                let value = &value(i)[..dice.below(100) as usize];
                a.put(&key, value).unwrap();
                b.put(&key, value);
                0
            }
            450..600 => {
                a.delete(&key).unwrap();
                b.delete(&key);
                1
            }
            600..980 => {
                assert_eq!(a.get(&key).unwrap(), b.get(&key), "step {i}");
                2
            }
            980..999 => {
                let few = dice.below(50) as usize;
                let row = a.range(&key, u64::MAX).take(few);
                let row: Vec<_> = row.map(|pair| pair.unwrap()).collect();
                assert_eq!(row, b.scan(&key, few), "step {i}");
                3
            }
            _ => {
                drop(a);
                a = Store::open(ours.as_ref(), options.clone()).unwrap();
                4
            }
        };
        done[what] += 1;
    }
    let all: Vec<_> = a.range(b"", u64::MAX).map(|p| p.unwrap()).collect();
    assert_eq!(all, b.scan(b"", usize::MAX));
    let [puts, gones, gets, ranges, opened] = done;
    println!("{puts} puts, {gones} gones, {gets} gets, {ranges} ranges");
    println!("opened again {opened} times; every answer the same");
}

fn time(what: &str, n: u64, work: impl FnOnce()) {
    let start = Instant::now();
    work();
    let speed = n as f64 / start.elapsed().as_secs_f64();
    println!("  {what:<22} {speed:>9.0} a second");
}

/// How many different things there are among these.
fn different(thrown: &[u64]) -> u64 {
    thrown
        .iter()
        .collect::<std::collections::HashSet<_>>()
        .len() as u64
}

const PAGE: usize = 4 << 20;
const SHELF: u64 = 16 << 20;
const FILE: u64 = 2 << 20;

fn speed_ours(dir: &str, n: u64) {
    println!("daybook");
    let options = Options {
        wait: false,
        page_size: PAGE,
        shelf_size: SHELF,
        file_size: FILE,
        ..Options::default()
    };
    let mut store = Store::open(dir.as_ref(), options).unwrap();
    let mut dice = Dice::new(1);
    let thrown: Vec<u64> = (0..n).map(|_| dice.below(n)).collect();
    let things = different(&thrown);
    time("write", n, || {
        for i in 0..n {
            store.put(&item(thrown[i as usize]), &value(i)).unwrap();
        }
    });
    let c = store.count;
    let written = (c.log + c.files + c.merged) as f64 / c.given as f64;
    let mut found = 0;
    time("read what is there", n / 4, || {
        for _ in 0..n / 4 {
            let key = item(thrown[dice.below(n) as usize]);
            found += store.get(&key).unwrap().is_some() as u64;
        }
    });
    time("read what is not", n / 4, || {
        for _ in 0..n / 4 {
            let key = [item(dice.below(n)), b"x".to_vec()].concat();
            assert!(store.get(&key).unwrap().is_none());
        }
    });
    let mut all = 0;
    time("read all in order", things, || {
        all = store.range(b"", u64::MAX).filter(|p| p.is_ok()).count();
    });
    println!("  {found} found, {all} things, written {written:.1} times");
}

fn speed_theirs(dir: &str, n: u64) {
    println!("RocksDB");
    let b = Rocks::open(dir, false, Some((PAGE, SHELF, FILE)));
    let mut dice = Dice::new(1);
    let thrown: Vec<u64> = (0..n).map(|_| dice.below(n)).collect();
    let things = different(&thrown);
    time("write", n, || {
        for i in 0..n {
            b.put(&item(thrown[i as usize]), &value(i));
        }
        b.settle();
    });
    let count =
        |name: &str| b.ticker(&format!("rocksdb.{name} COUNT :")) as f64;
    let written = count("wal.bytes")
        + count("flush.write.bytes")
        + count("compact.write.bytes");
    let written = written / (n * 116) as f64;
    let mut found = 0;
    time("read what is there", n / 4, || {
        for _ in 0..n / 4 {
            let key = item(thrown[dice.below(n) as usize]);
            found += b.get(&key).is_some() as u64;
        }
    });
    time("read what is not", n / 4, || {
        for _ in 0..n / 4 {
            let key = [item(dice.below(n)), b"x".to_vec()].concat();
            assert!(b.get(&key).is_none());
        }
    });
    let mut all = 0;
    time("read all in order", things, || {
        all = b.scan(b"", usize::MAX).len()
    });
    println!("  {found} found, {all} things, written {written:.1} times");
}

fn wait(ours: &str, theirs: &str, n: u64) {
    println!("waiting for the disk after each line");
    let mut a = Store::open(ours.as_ref(), Options::default()).unwrap();
    time("daybook", n, || {
        for i in 0..n {
            a.put(&item(i), &value(i)).unwrap();
        }
    });
    let b = Rocks::open(theirs, true, None);
    time("RocksDB", n, || {
        for i in 0..n {
            b.put(&item(i), &value(i));
        }
    });
}
