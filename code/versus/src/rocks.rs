//! The few functions of RocksDB that we need, through its C interface.
use std::ffi::{CStr, CString, c_char, c_int, c_uchar, c_void};
use std::ptr::null_mut;

type P = *mut c_void;
#[link(name = "rocksdb")]
unsafe extern "C" {
    fn rocksdb_options_create() -> P;
    fn rocksdb_options_set_create_if_missing(o: P, v: c_uchar);
    fn rocksdb_options_set_compression(o: P, v: c_int);
    fn rocksdb_options_set_write_buffer_size(o: P, v: usize);
    fn rocksdb_options_set_max_bytes_for_level_base(o: P, v: u64);
    fn rocksdb_options_set_target_file_size_base(o: P, v: u64);
    fn rocksdb_options_enable_statistics(o: P);
    fn rocksdb_options_statistics_get_string(o: P) -> *mut c_char;
    fn rocksdb_options_set_block_based_table_factory(o: P, t: P);
    fn rocksdb_block_based_options_create() -> P;
    fn rocksdb_block_based_options_set_filter_policy(t: P, f: P);
    fn rocksdb_filterpolicy_create_bloom_full(bits: f64) -> P;
    fn rocksdb_open(o: P, name: *const c_char, e: *mut *mut c_char) -> P;
    fn rocksdb_close(d: P);
    fn rocksdb_writeoptions_create() -> P;
    fn rocksdb_writeoptions_set_sync(o: P, v: c_uchar);
    fn rocksdb_readoptions_create() -> P;
    fn rocksdb_put(
        d: P,
        o: P,
        k: *const u8,
        kl: usize,
        v: *const u8,
        vl: usize,
        e: *mut *mut c_char,
    );
    fn rocksdb_delete(d: P, o: P, k: *const u8, kl: usize, e: *mut *mut c_char);
    fn rocksdb_get(
        d: P,
        o: P,
        k: *const u8,
        kl: usize,
        vl: *mut usize,
        e: *mut *mut c_char,
    ) -> *mut u8;
    fn rocksdb_free(p: *mut c_void);
    fn rocksdb_create_iterator(d: P, o: P) -> P;
    fn rocksdb_iter_seek(i: P, k: *const u8, kl: usize);
    fn rocksdb_iter_valid(i: P) -> c_uchar;
    fn rocksdb_iter_next(i: P);
    fn rocksdb_iter_key(i: P, l: *mut usize) -> *const u8;
    fn rocksdb_iter_value(i: P, l: *mut usize) -> *const u8;
    fn rocksdb_iter_destroy(i: P);
    fn rocksdb_wait_for_compact_options_create() -> P;
    fn rocksdb_wait_for_compact_options_set_flush(o: P, v: c_uchar);
    fn rocksdb_wait_for_compact(d: P, o: P, e: *mut *mut c_char);
}
pub struct Rocks {
    d: P,
    w: P,
    r: P,
    o: P,
}
fn ok(e: *mut c_char) {
    if !e.is_null() {
        panic!(
            "rocksdb: {}",
            unsafe { CStr::from_ptr(e) }.to_string_lossy()
        )
    }
}
impl Rocks {
    pub fn open(
        dir: &str,
        sync: bool,
        sizes: Option<(usize, u64, u64)>,
    ) -> Rocks {
        unsafe {
            let o = rocksdb_options_create();
            rocksdb_options_set_create_if_missing(o, 1);
            rocksdb_options_set_compression(o, 0);
            if let Some((page, shelf, file)) = sizes {
                rocksdb_options_set_write_buffer_size(o, page);
                rocksdb_options_set_max_bytes_for_level_base(o, shelf);
                rocksdb_options_set_target_file_size_base(o, file);
            }
            rocksdb_options_enable_statistics(o);
            let t = rocksdb_block_based_options_create();
            rocksdb_block_based_options_set_filter_policy(
                t,
                rocksdb_filterpolicy_create_bloom_full(10.0),
            );
            rocksdb_options_set_block_based_table_factory(o, t);
            let mut e = null_mut();
            let n = CString::new(dir).unwrap();
            let d = rocksdb_open(o, n.as_ptr(), &mut e);
            ok(e);
            let w = rocksdb_writeoptions_create();
            rocksdb_writeoptions_set_sync(w, sync as u8);
            Rocks {
                d,
                w,
                r: rocksdb_readoptions_create(),
                o,
            }
        }
    }
    pub fn put(&self, k: &[u8], v: &[u8]) {
        let mut e = null_mut();
        unsafe {
            rocksdb_put(
                self.d,
                self.w,
                k.as_ptr(),
                k.len(),
                v.as_ptr(),
                v.len(),
                &mut e,
            )
        };
        ok(e)
    }
    pub fn delete(&self, k: &[u8]) {
        let mut e = null_mut();
        unsafe { rocksdb_delete(self.d, self.w, k.as_ptr(), k.len(), &mut e) };
        ok(e)
    }
    pub fn get(&self, k: &[u8]) -> Option<Vec<u8>> {
        unsafe {
            let (mut e, mut l) = (null_mut(), 0);
            let p = rocksdb_get(
                self.d,
                self.r,
                k.as_ptr(),
                k.len(),
                &mut l,
                &mut e,
            );
            ok(e);
            if p.is_null() {
                return None;
            }
            let v = std::slice::from_raw_parts(p, l).to_vec();
            rocksdb_free(p as _);
            Some(v)
        }
    }
    pub fn scan(&self, from: &[u8], n: usize) -> Vec<(Vec<u8>, Vec<u8>)> {
        unsafe {
            let i = rocksdb_create_iterator(self.d, self.r);
            rocksdb_iter_seek(i, from.as_ptr(), from.len());
            let mut out = vec![];
            while out.len() < n && rocksdb_iter_valid(i) == 1 {
                let (mut a, mut b) = (0, 0);
                let (k, v) = (
                    rocksdb_iter_key(i, &mut a),
                    rocksdb_iter_value(i, &mut b),
                );
                out.push((
                    std::slice::from_raw_parts(k, a).to_vec(),
                    std::slice::from_raw_parts(v, b).to_vec(),
                ));
                rocksdb_iter_next(i);
            }
            rocksdb_iter_destroy(i);
            out
        }
    }
    pub fn settle(&self) {
        unsafe {
            let o = rocksdb_wait_for_compact_options_create();
            rocksdb_wait_for_compact_options_set_flush(o, 1);
            let mut e = null_mut();
            rocksdb_wait_for_compact(self.d, o, &mut e);
            ok(e)
        }
    }
    pub fn ticker(&self, n: &str) -> u64 {
        let s = unsafe {
            CStr::from_ptr(rocksdb_options_statistics_get_string(self.o))
        }
        .to_string_lossy()
        .into_owned();
        s.lines()
            .find(|l| l.starts_with(&format!("{n} ")))
            .and_then(|l| l.rsplit(' ').next()?.parse().ok())
            .unwrap_or(0)
    }
}
impl Drop for Rocks {
    fn drop(&mut self) {
        unsafe { rocksdb_close(self.d) }
    }
}
