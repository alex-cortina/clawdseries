//! "Start with Windows": a value in HKCU\Software\Microsoft\Windows\CurrentVersion\Run that starts
//! `arctis.exe --tray` (hidden, tray icon only) at sign-in. No admin needed.

use std::ffi::c_void;

const HKEY_CURRENT_USER: isize = 0x8000_0001u32 as i32 as isize;
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE: &str = "clawdseries";
const REG_SZ: u32 = 1;
const RRF_RT_REG_SZ: u32 = 0x2;

#[link(name = "advapi32")]
extern "system" {
    fn RegSetKeyValueW(key: isize, sub: *const u16, name: *const u16, ty: u32, data: *const c_void, len: u32) -> i32;
    fn RegDeleteKeyValueW(key: isize, sub: *const u16, name: *const u16) -> i32;
    fn RegGetValueW(key: isize, sub: *const u16, name: *const u16, flags: u32, ty: *mut u32, data: *mut c_void, len: *mut u32) -> i32;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// The command line saved in the Run key.
fn command() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    Some(format!("\"{}\" --tray", exe.display()))
}

/// True when the Run value exists and points at this .exe.
pub fn enabled() -> bool {
    let mut buf = vec![0u16; 1024];
    let mut len = (buf.len() * 2) as u32;
    let r = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, wide(RUN_KEY).as_ptr(), wide(VALUE).as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut len)
    };
    if r != 0 {
        return false;
    }
    let text = String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1)]);
    command().is_some_and(|c| c.eq_ignore_ascii_case(&text))
}

pub fn set(on: bool) -> bool {
    unsafe {
        if on {
            let Some(cmd) = command() else { return false };
            let data = wide(&cmd);
            RegSetKeyValueW(HKEY_CURRENT_USER, wide(RUN_KEY).as_ptr(), wide(VALUE).as_ptr(), REG_SZ, data.as_ptr().cast(), (data.len() * 2) as u32) == 0
        } else {
            let r = RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(RUN_KEY).as_ptr(), wide(VALUE).as_ptr());
            r == 0 || r == 2 // 2 = not there, already off
        }
    }
}
