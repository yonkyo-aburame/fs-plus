//! Journal local : `~/Library/Application Support/FS Plus/fs-plus.log`.

use std::ffi::{c_char, c_int, c_long};
use std::{fs, io::Write, path::PathBuf};

pub fn dir() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("HOME")?)
        .join("Library")
        .join("Application Support")
        .join("FS Plus");
    fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

#[repr(C)]
struct Tm {
    sec: c_int,
    min: c_int,
    hour: c_int,
    mday: c_int,
    mon: c_int,
    year: c_int,
    wday: c_int,
    yday: c_int,
    isdst: c_int,
    gmtoff: c_long,
    zone: *const c_char,
}

extern "C" {
    fn time(t: *mut c_long) -> c_long;
    fn localtime_r(t: *const c_long, tm: *mut Tm) -> *mut Tm;
}

fn stamp() -> String {
    unsafe {
        let now = time(std::ptr::null_mut());
        let mut tm: Tm = std::mem::zeroed();
        if localtime_r(&now, &mut tm).is_null() {
            return String::new();
        }
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            tm.year + 1900,
            tm.mon + 1,
            tm.mday,
            tm.hour,
            tm.min,
            tm.sec
        )
    }
}

pub fn line(text: &str) {
    let Some(path) = dir().map(|d| d.join("fs-plus.log")) else {
        return;
    };
    let big = fs::metadata(&path).is_ok_and(|m| m.len() > 200_000);
    let file = fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(!big)
        .truncate(big)
        .open(path);
    if let Ok(mut file) = file {
        let _ = writeln!(
            file,
            "{} {}",
            stamp(),
            text.replace(['\r', '\n'], " ")
        );
    }
}
