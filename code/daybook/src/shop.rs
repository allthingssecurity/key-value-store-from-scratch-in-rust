//! Nell's counter: you type, and the store answers.
use crate::line::Line;
use crate::page::Page;
use crate::store::{Options, Store};
use std::io::{Result, Write, stdin, stdout};
use std::path::Path;

pub fn open_shop(dir: &Path) -> Result<()> {
    let mut store = Store::open(dir, Options::default())?;
    loop {
        print!("> ");
        stdout().flush()?;
        let mut typed = String::new();
        if stdin().read_line(&mut typed)? == 0 {
            println!();
            return Ok(());
        }
        let words: Vec<&str> = typed.split_whitespace().collect();
        match words[..] {
            ["put", key, value] => {
                store.put(key.as_bytes(), value.as_bytes())?
            }
            ["gone", key] => store.delete(key.as_bytes())?,
            ["get", key] => match store.get(key.as_bytes())? {
                Some(value) => println!("{}", text(&value)),
                None => println!("there is none"),
            },
            ["page"] => show_page(store.page()),
            ["away"] => store.put_away()?,
            ["files"] => {
                for (n, shelf) in store.shelves().iter().enumerate() {
                    for file in shelf {
                        println!("shelf {n}: {}", file.path.display());
                        for line in file.lines(b"") {
                            show(&line?);
                        }
                    }
                }
            }
            _ => {
                println!("put KEY VALUE, gone KEY, get KEY, page, away, files")
            }
        }
    }
}

pub fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn show_page(page: &Page) {
    page.lines().for_each(show);
}

fn show(line: &Line) {
    let value = match &line.value {
        Some(value) => text(value),
        None => "gone".to_string(),
    };
    println!("  line {:<3} {:<10} {value}", line.number, text(&line.key));
}
