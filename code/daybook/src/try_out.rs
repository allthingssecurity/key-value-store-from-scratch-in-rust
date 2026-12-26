//! Things to try out: one or two for each chapter.
use crate::dice::Dice;
use crate::store::{Options, Store};
use crate::table::{BYTES, READS};
use std::collections::BTreeMap;
use std::fs;
use std::io::Result;
use std::path::Path;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;

pub fn item(i: u64) -> Vec<u8> {
    format!("item{i:06}").into_bytes()
}

/// Chapter 2: how many lines do we look at, to answer one question?
pub fn looks() -> Result<()> {
    println!("lines  notebook  sorted page");
    for lines in [100, 1_000, 10_000, 100_000] {
        let mut dice = Dice::new(1);
        let things = lines / 10;
        let mut notebook: Vec<Vec<u8>> = vec![];
        for _ in 0..lines {
            notebook.push(item(dice.below(things)));
        }
        let mut page = notebook.clone();
        page.sort();
        page.dedup();
        let (mut a, mut b, asked) = (0, 0, 200);
        for _ in 0..asked {
            // half of the questions are about things we don't have
            let key = item(dice.below(things * 2));
            a += notebook.iter().rev().take_while(|k| **k != key).count() + 1;
            let _ = page.binary_search_by(|k| {
                b += 1;
                k.cmp(&key)
            });
        }
        println!("{lines:>6}  {:>7}  {:>7}", a / asked, b / asked);
    }
    Ok(())
}

/// Chapter 3: what does it cost to wait for the disk?
pub fn waits(dir: &Path) -> Result<()> {
    for (together, wait) in [(1u64, true), (100, true), (1, false)] {
        let options = Options {
            wait,
            ..Options::default()
        };
        let mut store = Store::open(&empty(dir)?, options)?;
        let (start, rounds) = (Instant::now(), if wait { 200 } else { 50_000 });
        for r in 0..rounds {
            let change = |i| (item(r * together + i), Some(b"1".to_vec()));
            store.write((0..together).map(change).collect())?;
        }
        let speed = (rounds * together) as f64 / start.elapsed().as_secs_f64();
        let how = if wait { "waiting" } else { "not waiting" };
        println!("{how}, {together:>3} at a time: {speed:>7.0} lines a second");
    }
    Ok(())
}

/// Chapter 3: cuts the log at every place, and opens the shop each time.
pub fn cuts(dir: &Path) -> Result<()> {
    let dir = empty(dir)?;
    let options = Options {
        wait: false,
        ..Options::default()
    };
    let mut store = Store::open(&dir, options.clone())?;
    for i in 1..=5 {
        // two lines that belong together
        let n = i.to_string().into_bytes();
        let change = |key: &str| (key.into(), Some(n.clone()));
        store.write(vec![change("apples"), change("cash")])?;
    }
    drop(store);
    let path = dir.join("000001.log");
    let log = fs::read(&path)?;
    let mut seen = [0; 6];
    for len in 0..=log.len() {
        fs::write(&path, &log[..len])?;
        let store = Store::open(&dir, options.clone())?;
        let get = |key: &str| store.get(key.as_bytes()).unwrap();
        assert_eq!(get("apples"), get("cash"), "half of an entry");
        let n = get("apples").map_or(0, |v| (v[0] - b'0') as usize);
        seen[n] += 1;
    }
    println!(
        "the log has {} bytes; opened {} times",
        log.len(),
        log.len() + 1
    );
    for (n, times) in seen.iter().enumerate() {
        println!("{times:>4} times with {n} of 5 entries");
    }
    Ok(())
}

/// An empty folder. For safety it only empties what this program made.
fn empty(dir: &Path) -> Result<std::path::PathBuf> {
    if dir.exists() {
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            let end = path.extension().and_then(|e| e.to_str());
            let list = path.file_name().is_some_and(|n| n == "LIST");
            if list || matches!(end, Some("log" | "sorted" | "new")) {
                fs::remove_file(path)?;
            }
        }
    }
    Ok(dir.to_path_buf())
}

/// A value of a hundred bytes that says which line it comes from.
fn value(i: u64) -> Vec<u8> {
    format!("{i:0>100}").into_bytes()
}

/// Chapter 4: writes many lines about half as many things.
pub fn fill(dir: &Path, lines: u64) -> Result<()> {
    let options = Options {
        wait: false,
        ..Options::default()
    };
    let mut store = Store::open(&empty(dir)?, options)?;
    let mut dice = Dice::new(4);
    for i in 0..lines {
        store.put(&item(dice.below(lines / 2)), &value(i))?;
    }
    show_files(&store);
    Ok(())
}

pub fn show_files(store: &Store) {
    println!("on the page: {} lines", store.page().lines().count());
    for (n, shelf) in store.shelves().iter().enumerate() {
        let size: u64 = shelf.iter().map(|file| file.size).sum();
        if size > 0 {
            println!("shelf {n}: {:>3} files, {size:>9} bytes", shelf.len());
        }
    }
}

/// Chapter 4: asks one question, and says what it cost.
pub fn find(dir: &Path, key: &str) -> Result<()> {
    let store = Store::open(dir, Options::default())?;
    READS.store(0, Relaxed);
    BYTES.store(0, Relaxed);
    match store.get(key.as_bytes())? {
        Some(value) => println!("found, {} bytes", value.len()),
        None => println!("there is none"),
    }
    println!("went to the disk {} times", READS.load(Relaxed));
    println!("read {} bytes", BYTES.load(Relaxed));
    Ok(())
}

/// Small sizes, so that much happens after few lines.
fn small() -> Options {
    Options {
        wait: false,
        page_size: 2_000,
        block_size: 256,
        shelf_size: 8_000,
        file_size: 2_000,
        ..Options::default()
    }
}

/// Chapter 4: lets the power go off at each step, one after the other.
pub fn interrupt(dir: &Path) -> Result<()> {
    let (mut left_over, mut at) = (0, 0);
    loop {
        at += 1;
        let dir = empty(dir)?;
        let options = Options {
            power_off_at: Some(at),
            ..small()
        };
        let mut store = Store::open(&dir, options)?;
        let (mut dice, mut truth) = (Dice::new(9), BTreeMap::new());
        let mut off = false;
        for i in 0..600 {
            let key = item(dice.below(100));
            let value = (dice.below(4) > 0).then(|| i.to_string().into_bytes());
            // the line is in the log before anything else happens
            truth.insert(key.clone(), value.clone());
            if store.write(vec![(key, value)]).is_err() {
                off = true;
                break;
            }
        }
        drop(store);
        let before = fs::read_dir(&dir)?.count();
        let store = Store::open(&dir, small())?;
        left_over += before - fs::read_dir(&dir)?.count();
        for i in 0..100 {
            let wanted = truth.get(&item(i)).cloned().flatten();
            assert_eq!(store.get(&item(i))?, wanted, "off at step {at}");
        }
        if !off {
            break;
        }
    }
    println!("the power went off at {} different steps", at - 1);
    println!("every time the shop opened again and all was right");
    println!("files swept away that no list knew: {left_over}");
    Ok(())
}

/// Chapter 5: changes one bit of a file.
pub fn spoil(path: &Path, place: usize) -> Result<()> {
    let mut bytes = fs::read(path)?;
    bytes[place] ^= 1;
    fs::write(path, bytes)
}

/// Chapter 6: asks for things that were never there.
pub fn missing(dir: &Path) -> Result<()> {
    println!("boxes a key  blocks read  bytes for the filters");
    let mut plain = 0;
    for boxes_per_key in [0, 5, 10, 15] {
        let o = Options {
            wait: false,
            boxes_per_key,
            ..Options::default()
        };
        let o = Options {
            top_files: usize::MAX,
            ..o
        };
        let mut store = Store::open(&empty(dir)?, o)?;
        let mut dice = Dice::new(6);
        for i in 0..50_000 {
            store.put(&item(dice.below(50_000)), &value(i))?;
        }
        store.put_away()?;
        let size: u64 = store.shelves()[0].iter().map(|f| f.size).sum();
        plain = if boxes_per_key == 0 { size } else { plain };
        READS.store(0, Relaxed);
        for _ in 0..10_000 {
            let key = [item(dice.below(50_000)), b"x".to_vec()].concat();
            assert_eq!(store.get(&key)?, None);
        }
        let reads = READS.load(Relaxed);
        println!("{boxes_per_key:>11}  {reads:>11}  {:>21}", size - plain);
    }
    Ok(())
}

/// Chapter 7: three ways to deal with many files.
pub fn ways(dir: &Path) -> Result<()> {
    let usual = Options {
        wait: false,
        page_size: 1 << 16,
        shelf_size: 1 << 20,
        ..Options::default()
    };
    let never = Options {
        top_files: usize::MAX,
        ..usual.clone()
    };
    let one = Options {
        shelf_size: u64::MAX,
        ..usual.clone()
    };
    println!("               written  files  blocks a question  on disk");
    for (name, o) in [
        ("never merge", never),
        ("one long shelf", one),
        ("shelves", usual),
    ] {
        let mut store = Store::open(&empty(dir)?, o)?;
        let (mut dice, lines) = (Dice::new(7), 100_000);
        for i in 0..lines {
            store.put(&item(dice.below(lines / 2)), &value(i))?;
        }
        let c = store.count;
        let written = (c.log + c.files + c.merged) as f64 / c.given as f64;
        READS.store(0, Relaxed);
        for _ in 0..10_000 {
            store.get(&item(dice.below(lines / 2)))?;
        }
        let reads = READS.load(Relaxed) as f64 / 10_000.0;
        let files = store.shelves().iter().flatten();
        let size: u64 = files.clone().map(|f| f.size).sum();
        println!(
            "{name:<14} {written:>7.1}  {:>5}  {reads:>17.2}  {:>4} MB",
            files.count(),
            size / 1_000_000
        );
    }
    Ok(())
}

/// Chapter 8: the candles are sold out. Do they stay away?
pub fn candles(dir: &Path, careless: bool) -> Result<()> {
    let options = Options {
        careless,
        ..small()
    };
    let mut store = Store::open(&empty(dir)?, options)?;
    let mut dice = Dice::new(8);
    let mut busy = |store: &mut Store, lines| -> Result<()> {
        for i in 0..lines {
            store.put(&item(dice.below(2_000)), &value(i))?;
        }
        Ok(())
    };
    let ask = |store: &Store, when: &str| -> Result<()> {
        let there = store.get(b"item001000-candles")?.is_some();
        let word = if there {
            "there are candles"
        } else {
            "no candles"
        };
        println!("{when}: {word}");
        Ok(())
    };
    store.put(b"item001000-candles", b"7")?;
    busy(&mut store, 3_000)?;
    ask(&store, "after 3,000 more lines")?;
    store.delete(b"item001000-candles")?;
    ask(&store, "right after the last one was sold")?;
    for _ in 0..4 {
        busy(&mut store, 50)?;
        ask(&store, "after 50 more lines")?;
    }
    Ok(())
}

/// Chapter 9: counts the goods while the shop is open.
pub fn stocktaking(dir: &Path) -> Result<()> {
    let mut store = Store::open(&empty(dir)?, small())?;
    let mut dice = Dice::new(9);
    // a hundred things, ten of each: a thousand in all
    for i in 0..100 {
        store.put(&item(i), b"10")?;
    }
    let count = |store: &Store, key: &[u8], view| -> Result<u64> {
        Ok(store.get_at(key, view)?.map_or(0, |v| number(&v)))
    };
    let view = store.view();
    let (mut careless, mut careful) = (0, 0);
    for i in 0..100 {
        careless += count(&store, &item(i), u64::MAX)?;
        careful += count(&store, &item(i), view)?;
        // meanwhile, somebody moves things from one box to another
        for _ in 0..50 {
            let (a, b) = (item(dice.below(100)), item(dice.below(100)));
            let n = count(&store, &a, u64::MAX)?;
            if n > 0 && a != b {
                let m = count(&store, &b, u64::MAX)?;
                let row = |k, n: u64| (k, Some(n.to_string().into_bytes()));
                store.write(vec![row(a, n - 1), row(b, m + 1)])?;
            }
        }
    }
    println!("counted while things moved: {careless}");
    println!("counted at view {view}:       {careful}");
    let lines: usize = lines_in(&store)?;
    store.close_view(view);
    println!("lines in the files with the view: {lines}");
    for _ in 0..2_000 {
        store.put(&item(dice.below(100)), b"10")?;
    }
    println!("and some time after closing it:   {}", lines_in(&store)?);
    Ok(())
}

fn lines_in(store: &Store) -> Result<usize> {
    let mut n = 0;
    for file in store.shelves().iter().flatten() {
        for line in file.lines(b"") {
            line?;
            n += 1;
        }
    }
    Ok(n)
}

fn number(bytes: &[u8]) -> u64 {
    crate::shop::text(bytes).parse().unwrap_or(0)
}

/// Chapter 10: compares every answer with a list kept in memory.
pub fn same(dir: &Path, steps: u64, seed: u64) -> Result<()> {
    let options = Options {
        wait: false,
        page_size: 5_000,
        block_size: 256,
        shelf_size: 20_000,
        file_size: 5_000,
        ..Options::default()
    };
    let mut store = Store::open(&empty(dir)?, options.clone())?;
    let (mut dice, mut truth) = (Dice::new(seed), BTreeMap::new());
    let mut old = vec![]; // old views, each with a copy of the truth
    let mut done = [0; 6];
    for i in 0..steps {
        let key = item(dice.below(2_000));
        let what = match dice.below(5000) {
            0..2250 => {
                let value = i.to_string().into_bytes();
                store.put(&key, &value)?;
                truth.insert(key, value);
                0
            }
            2250..3000 => {
                store.delete(&key)?;
                truth.remove(&key);
                1
            }
            3000..4900 => {
                assert_eq!(store.get(&key)?.as_ref(), truth.get(&key));
                2
            }
            4900..4975 => {
                let ours = store.range(&key, u64::MAX).take(30);
                let ours: Vec<_> = ours.collect::<Result<_>>()?;
                let right = truth.range(key..).take(30);
                assert!(ours.iter().map(|(k, v)| (k, v)).eq(right));
                3
            }
            4975..4999 => {
                if old.len() == 3 {
                    let (view, copy): (u64, BTreeMap<_, _>) = old.remove(0);
                    let ours: Vec<_> =
                        store.range(b"", view).collect::<Result<_>>()?;
                    assert!(ours.into_iter().eq(copy));
                    store.close_view(view);
                }
                old.push((store.view(), truth.clone()));
                4
            }
            _ => {
                old.clear(); // views end when the shop is closed
                drop(store);
                store = Store::open(dir, options.clone())?;
                5
            }
        };
        done[what] += 1;
    }
    let [puts, gones, gets, ranges, views, opened] = done;
    println!("{puts} puts, {gones} gones, {gets} gets, {ranges} ranges");
    println!("{views} old views, opened again {opened} times");
    println!("every answer was right");
    Ok(())
}

/// Chapter 10: writes until somebody stops it, and says what is written.
pub fn write_on(dir: &Path) -> Result<()> {
    let mut store = Store::open(dir, small())?;
    let mut n = store.get(b"count")?.map_or(0, |v| number(&v));
    loop {
        n += 1;
        store.write(entry(n))?;
        println!("{n}");
    }
}

/// Entry `n`: two things that always change together, and the count.
fn entry(n: u64) -> Vec<(Vec<u8>, Option<Vec<u8>>)> {
    let text = Some(n.to_string().into_bytes());
    let value = if n.is_multiple_of(5) {
        None
    } else {
        text.clone()
    };
    let left = format!("left{:03}", n % 300).into_bytes();
    let right = format!("right{:03}", n % 300).into_bytes();
    vec![
        (left, value.clone()),
        (right, value),
        (b"count".into(), text),
    ]
}

/// Chapter 10: starts `write_on` again and again, and kills it.
pub fn kill(dir: &Path, rounds: u64) -> Result<()> {
    use std::process::{Command, Stdio};
    let (dir, mut dice) = (empty(dir)?, Dice::new(10));
    let (mut lost, mut count) = (0, 0);
    for _ in 0..rounds {
        let mut child = Command::new(std::env::current_exe()?)
            .arg("write-on")
            .arg(&dir)
            .stdout(Stdio::piped())
            .spawn()?;
        let wait =
            std::time::Duration::from_micros(5_000 + dice.below(150_000));
        let mut said = child.stdout.take().unwrap();
        let reader = std::thread::spawn(move || {
            let mut text = String::new();
            let _ = std::io::Read::read_to_string(&mut said, &mut text);
            // the last line may have been cut off in the middle
            let whole = text.rfind('\n').map_or("", |i| &text[..i]);
            whole
                .lines()
                .last()
                .and_then(|l| l.parse().ok())
                .unwrap_or(0)
        });
        std::thread::sleep(wait);
        child.kill()?;
        child.wait()?;
        let promised: u64 = reader.join().unwrap();
        let store = Store::open(&dir, small())?;
        count = store.get(b"count")?.map_or(0, |v| number(&v));
        lost += u64::from(count < promised);
        for slot in 0..300.min(count) {
            let n = count - slot;
            for (key, value) in entry(n).into_iter().take(2) {
                assert_eq!(store.get(&key)?, value, "entry {n} of {count}");
            }
        }
    }
    println!("killed {rounds} times, {count} entries written");
    println!("promised entries that were lost: {lost}");
    Ok(())
}

/// A folder of its own for each test.
#[cfg(test)]
fn test_dir(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("daybook-{}-{name}", std::process::id()))
}

#[test]
fn a_cut_log_opens() {
    let dir = test_dir("cuts");
    cuts(&dir).unwrap();
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn power_off_at_every_step() {
    let dir = test_dir("interrupt");
    interrupt(&dir).unwrap();
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn same_as_a_list_in_memory() {
    let dir = test_dir("same");
    same(&dir, 20_000, 1).unwrap();
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn only_one_at_a_time() {
    let dir = test_dir("lock");
    let first = Store::open(&dir, small()).unwrap();
    assert!(Store::open(&dir, small()).is_err());
    drop(first);
    assert!(Store::open(&dir, small()).is_ok());
    fs::remove_dir_all(dir).unwrap();
}

/// A few entries with one thing, and the bytes of their log.
#[cfg(test)]
fn five_entries(dir: &Path) -> (std::path::PathBuf, Vec<u8>) {
    let mut store = Store::open(dir, Options::default()).unwrap();
    for i in 1..=5 {
        store.put(b"apples", i.to_string().as_bytes()).unwrap();
    }
    let path = dir.join("000001.log");
    let log = fs::read(&path).unwrap();
    (path, log)
}

#[test]
fn after_a_cut_we_can_go_on_writing() {
    let dir = test_dir("go-on");
    let (path, log) = five_entries(&dir);
    fs::write(&path, &log[..log.len() - 3]).unwrap();
    let mut store = Store::open(&dir, Options::default()).unwrap();
    store.put(b"bread", b"12").unwrap();
    drop(store);
    let store = Store::open(&dir, Options::default()).unwrap();
    assert!(store.page().lines().any(|line| line.key == b"bread"));
    drop(store);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_spoiled_entry_is_not_believed() {
    let dir = test_dir("spoiled");
    let (path, mut log) = five_entries(&dir);
    let end = log.len() - 1; // the value of the last entry
    log[end] ^= 2;
    fs::write(&path, &log).unwrap();
    let store = Store::open(&dir, Options::default()).unwrap();
    let line = store.page().lines().next().unwrap();
    assert_eq!(line.value.as_deref(), Some(&b"4"[..]));
    drop(store);
    fs::remove_dir_all(dir).unwrap();
}
