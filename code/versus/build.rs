//! Tells the linker where RocksDB is, if ROCKSDB_DIR says so.
fn main() {
    println!("cargo:rerun-if-env-changed=ROCKSDB_DIR");
    if let Ok(dir) = std::env::var("ROCKSDB_DIR") {
        println!("cargo:rustc-link-search=native={dir}/lib");
    }
}
