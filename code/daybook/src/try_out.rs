//! Things to try out: one or two for each chapter.
use crate::dice::Dice;
use std::io::Result;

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
