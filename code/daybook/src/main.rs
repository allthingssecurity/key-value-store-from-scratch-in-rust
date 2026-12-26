//! `daybook`: a small key-value store.

mod dice;
mod filter;
mod line;
mod list;
mod log;
mod merge;
mod page;
mod shop;
mod store;
mod sum;
mod table;
mod try_out;

use std::io::Result;
use std::path::Path;

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(|w| w.as_str()).collect();
    if let Err(e) = run(&words) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn run(words: &[&str]) -> Result<()> {
    match words {
        ["shop", dir] => shop::open_shop(Path::new(dir)),
        ["looks"] => try_out::looks(),
        ["waits", dir] => try_out::waits(Path::new(dir)),
        ["cuts", dir] => try_out::cuts(Path::new(dir)),
        ["fill", dir, lines] => try_out::fill(Path::new(dir), number(lines)),
        ["find", dir, key] => try_out::find(Path::new(dir), key),
        ["interrupt", dir] => try_out::interrupt(Path::new(dir)),
        ["spoil", file, place] => {
            try_out::spoil(Path::new(file), number(place) as usize)
        }
        ["missing", dir] => try_out::missing(Path::new(dir)),
        ["ways", dir] => try_out::ways(Path::new(dir)),
        ["candles", dir] => try_out::candles(Path::new(dir), false),
        ["candles", dir, "careless"] => try_out::candles(Path::new(dir), true),
        ["stocktaking", dir] => try_out::stocktaking(Path::new(dir)),
        ["same", dir, steps, seed] => {
            try_out::same(Path::new(dir), number(steps), number(seed))
        }
        ["write-on", dir] => try_out::write_on(Path::new(dir)),
        ["kill", dir, rounds] => try_out::kill(Path::new(dir), number(rounds)),
        _ => {
            println!("daybook {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
    }
}

fn number(word: &str) -> u64 {
    word.replace(',', "").parse().unwrap_or(0)
}
