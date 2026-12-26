//! `daybook`: a small key-value store.
#![allow(dead_code)] // some parts are waiting for a later chapter

mod dice;
mod line;
mod log;
mod page;
mod shop;
mod store;
mod sum;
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
        _ => {
            println!("daybook {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
    }
}
