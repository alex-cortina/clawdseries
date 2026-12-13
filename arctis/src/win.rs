//! Small Windows helpers shared by the other modules: UTF-16 strings, and the named mutex and
//! events that let two copies of the app find each other.

use std::ffi::c_void;

pub type Handle = *mut c_void;

#[link(name = "kernel32")]
extern "system" {
    pub fn CloseHandle(h: Handle) -> i32;
    pub fn GetLastError() -> u32;
    pub fn CreateEventW(sa: *const c_void, manual_reset: i32, initial: i32, name: *const u16) -> Handle;
    pub fn WaitForSingleObject(h: Handle, ms: u32) -> u32;
    fn OpenEventW(access: u32, inherit: i32, name: *const u16) -> Handle;
    fn SetEvent(h: Handle) -> i32;
    fn CreateMutexW(sa: *const c_void, owner: i32, name: *const u16) -> Handle;
}

const ERROR_ALREADY_EXISTS: u32 = 183;
const EVENT_MODIFY_STATE: u32 = 0x0002;
const WAIT_OBJECT_0: u32 = 0;
const INFINITE: u32 = 0xFFFF_FFFF;

/// A zero-terminated UTF-16 copy of `s`, for Windows calls.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Takes the named mutex for the life of the process. False when another copy already holds it.
pub fn first_copy(name: &str) -> bool {
    let m = unsafe { CreateMutexW(std::ptr::null(), 1, wide(name).as_ptr()) };
    !m.is_null() && unsafe { GetLastError() } != ERROR_ALREADY_EXISTS
}

/// Sets the named event, if the running copy has made it.
pub fn signal(name: &str) {
    unsafe {
        let h = OpenEventW(EVENT_MODIFY_STATE, 0, wide(name).as_ptr());
        if !h.is_null() {
            SetEvent(h);
            CloseHandle(h);
        }
    }
}

/// Makes the named event and calls `f` on a background thread each time another copy sets it.
/// Stops when `f` returns false.
pub fn on_signal(name: &'static str, mut f: impl FnMut() -> bool + Send + 'static) {
    std::thread::spawn(move || unsafe {
        let h = CreateEventW(std::ptr::null(), 0, 0, wide(name).as_ptr());
        if h.is_null() {
            return;
        }
        while WaitForSingleObject(h, INFINITE) == WAIT_OBJECT_0 {
            if !f() {
                break;
            }
        }
    });
}
