# A Key-Value Store from Scratch in Rust: the code

This is the code for the book **A Key-Value Store from Scratch in Rust: How LSM trees work, from a shop's notebook to a small RocksDB**, by Shashank Mohan Jain.

The program is called **daybook**. It keeps keys and values on the disk in the way that LevelDB, RocksDB and Cassandra do: a log, a sorted page in memory, sorted files with an index and a Bloom filter, levels that are merged, and snapshots.

daybook uses only the Rust standard library. **It is for learning.** For data that you depend on, take RocksDB.

## Try it

You need git and Rust from [rustup](https://rustup.rs). The program was tested on macOS on an Apple M-series Mac.

```
git clone https://github.com/allthingssecurity/key-value-store-from-scratch-in-rust.git
cd key-value-store-from-scratch-in-rust/code
cargo run -q -- shop myshop
```

| Command | What you see |
|---|---|
| `shop DIR` | the counter: `put`, `get`, `gone`, `page`, `away`, `files`, `view`, `at`, `range` |
| `looks` | how many lines one looks at, in a notebook and on a sorted page |
| `waits DIR` | what it costs to wait for the disk |
| `cuts DIR` | the log cut off at every place |
| `fill DIR LINES`, `find DIR KEY` | a full shop, and what one answer costs |
| `interrupt DIR` | the program stops at every step of its work |
| `spoil FILE PLACE` | changes one bit in a file |
| `missing DIR` | what the filters save |
| `ways DIR` | three ways of merging |
| `candles DIR [careless]` | a deleted thing that comes back, or doesn't |
| `stocktaking DIR` | counting while things move |
| `same DIR STEPS SEED` | random steps, compared with a list in memory |
| `kill DIR ROUNDS` | the program is killed again and again |

`versus/` compares daybook with RocksDB. It is a program of its own, and only this one needs RocksDB installed. The numbers from the book are in `results/`.

## One tag for each chapter

`git checkout ch05` gives the code as it stands at the end of chapter 5. The format of the files changes from chapter to chapter, so take a new folder for each.

| Tag | Chapter | What is new |
|---|---|---|
| `ch01` | Write it at the end | the program can say its name |
| `ch02` | The sorted page | lines, and the page in memory |
| `ch03` | The power goes off | the log, checksums, all or nothing |
| `ch04` | The page is full | sorted files, the list, the lock |
| `ch05` | One line in a long file | blocks and the index |
| `ch06` | Surely not here | the Bloom filter |
| `ch07` | Too many sheets | merging, and levels |
| `ch08` | Gone, but not yet | when a "gone" note may be thrown away |
| `ch09` | Yesterday's shop | snapshots and ranges |
| `ch10` | Next to the large ones | random tests, killing the program, RocksDB |

The code has the MIT licence, see `LICENSE`.
