//! Nell's counter: you type, and the store answers.
use crate::line::Line;
use crate::page::Page;
use std::io::{Result, Write, stdin, stdout};

pub fn open_shop() -> Result<()> {
    let mut page = Page::default();
    let mut number = 0;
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
                number += 1;
                let value = Some(value.into());
                page.put(Line {
                    number,
                    key: key.into(),
                    value,
                });
            }
            ["gone", key] => {
                number += 1;
                page.put(Line {
                    number,
                    key: key.into(),
                    value: None,
                });
            }
            ["get", key] => match page.get(key.as_bytes()) {
                Some(Line { value: Some(v), .. }) => println!("{}", text(&v)),
                _ => println!("there is none"),
            },
            ["page"] => show_page(&page),
            _ => println!("put KEY VALUE, gone KEY, get KEY, page"),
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
