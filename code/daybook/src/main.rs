//! `daybook`: a small key-value store.
#![allow(dead_code)] // some parts are waiting for a later chapter

mod dice;
mod line;
mod page;
mod shop;
mod try_out;

use std::io::Result;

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
        ["shop"] => shop::open_shop(),
        ["looks"] => try_out::looks(),
        _ => {
            println!("daybook {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
    }
}
