//! Tiny Windows HID access with no crates: find a device by VID/PID/interface, send Output reports,
//! and ask one-byte questions (send a command, read the Input report that answers it).

use crate::win::{CloseHandle, CreateEventW, GetLastError, Handle, WaitForSingleObject};
use std::ffi::c_void;

/// The Arctis Pro Wireless base station: USB 1038:1290, interface 0.
const BASE_VID: u16 = 0x1038;
const BASE_PID: u16 = 0x1290;
const BASE_INTERFACE: u8 = 0;

/// Output report size on this interface: 1 report-ID byte + 32 data bytes.
const REPORT_LEN: usize = 33;

/// How long `query` waits for an answer.
const QUERY_TIMEOUT_MS: u32 = 500;

#[repr(C)]
#[derive(Clone, Copy)]
struct Guid {
    d1: u32,
    d2: u16,
    d3: u16,
    d4: [u8; 8],
}

#[repr(C)]
struct SpDeviceInterfaceData {
    cb_size: u32,
    class_guid: Guid,
    flags: u32,
    reserved: usize,
}

#[repr(C)]
struct Overlapped {
    internal: usize,
    internal_high: usize,
    offset: u64,
    event: Handle,
}

#[link(name = "hid")]
extern "system" {
    fn HidD_GetHidGuid(guid: *mut Guid);
    fn HidD_SetOutputReport(h: Handle, buf: *const c_void, len: u32) -> u8;
    fn HidD_FlushQueue(h: Handle) -> u8;
    fn HidD_SetFeature(h: Handle, buf: *const c_void, len: u32) -> u8;
}

#[link(name = "setupapi")]
extern "system" {
    fn SetupDiGetClassDevsW(guid: *const Guid, enumerator: *const u16, parent: Handle, flags: u32) -> Handle;
    fn SetupDiEnumDeviceInterfaces(
        set: Handle,
        info: *const c_void,
        guid: *const Guid,
        index: u32,
        data: *mut SpDeviceInterfaceData,
    ) -> i32;
    fn SetupDiGetDeviceInterfaceDetailW(
        set: Handle,
        data: *const SpDeviceInterfaceData,
        detail: *mut u8,
        size: u32,
        required: *mut u32,
        info: *mut c_void,
    ) -> i32;
    fn SetupDiDestroyDeviceInfoList(set: Handle) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateFileW(name: *const u16, access: u32, share: u32, sa: *const c_void, disposition: u32, flags: u32, template: Handle) -> Handle;
    fn ReadFile(h: Handle, buf: *mut c_void, len: u32, read: *mut u32, ov: *mut Overlapped) -> i32;
    fn CancelIoEx(h: Handle, ov: *mut Overlapped) -> i32;
    fn GetOverlappedResult(h: Handle, ov: *mut Overlapped, done: *mut u32, wait: i32) -> i32;
}

const INVALID_HANDLE: Handle = -1isize as Handle;
const DIGCF_PRESENT: u32 = 0x2;
const DIGCF_DEVICEINTERFACE: u32 = 0x10;
const GENERIC_READ_WRITE: u32 = 0x8000_0000 | 0x4000_0000;
const FILE_SHARE_READ_WRITE: u32 = 0x1 | 0x2;
const OPEN_EXISTING: u32 = 3;
const FILE_FLAG_OVERLAPPED: u32 = 0x4000_0000;

/// One USB conversation at a time: settings sends, battery reads and screen frames must not interleave.
static IO_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub fn lock() -> std::sync::MutexGuard<'static, ()> {
    IO_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// Opens the base station.
pub fn open_base() -> Result<Device, String> {
    Device::open(BASE_VID, BASE_PID, BASE_INTERFACE)
}

pub struct Device(Handle);

impl Drop for Device {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

impl Device {
    /// Opens the HID interface whose path contains `vid_XXXX&pid_XXXX&mi_NN`.
    pub fn open(vid: u16, pid: u16, interface: u8) -> Result<Device, String> {
        let want = format!("vid_{vid:04x}&pid_{pid:04x}&mi_{interface:02x}");
        for path in hid_paths() {
            if !path.to_lowercase().contains(&want) {
                continue;
            }
            let wide = crate::win::wide(&path);
            // Overlapped, so a read can time out instead of waiting forever.
            let h = unsafe {
                CreateFileW(
                    wide.as_ptr(),
                    GENERIC_READ_WRITE,
                    FILE_SHARE_READ_WRITE,
                    std::ptr::null(),
                    OPEN_EXISTING,
                    FILE_FLAG_OVERLAPPED,
                    std::ptr::null_mut(),
                )
            };
            if h != INVALID_HANDLE {
                return Ok(Device(h));
            }
        }
        Err(format!("no openable HID device matching {want}"))
    }

    /// Sends one command as a zero-padded Output report with report ID 0.
    pub fn command(&self, bytes: &[u8]) -> Result<(), String> {
        let mut buf = [0u8; REPORT_LEN];
        buf[1..1 + bytes.len()].copy_from_slice(bytes);
        let ok = unsafe { HidD_SetOutputReport(self.0, buf.as_ptr().cast(), REPORT_LEN as u32) };
        if ok != 0 {
            Ok(())
        } else {
            Err(format!("Windows error {}", unsafe { GetLastError() }))
        }
    }

    /// Sends a whole Feature report (the first byte is the report ID).
    pub fn feature(&self, report: &[u8]) -> Result<(), String> {
        let ok = unsafe { HidD_SetFeature(self.0, report.as_ptr().cast(), report.len() as u32) };
        if ok != 0 {
            Ok(())
        } else {
            Err(format!("Windows error {}", unsafe { GetLastError() }))
        }
    }

    /// Sends `[cmd, 0xAA]` and returns the first data byte of the Input report that answers it,
    /// or None if no answer comes in time.
    pub fn query(&self, cmd: u8) -> Option<u8> {
        unsafe {
            HidD_FlushQueue(self.0); // drop old reports, so the next one is our answer
            self.command(&[cmd, 0xAA]).ok()?;
            let mut buf = [0u8; REPORT_LEN];
            let event = CreateEventW(std::ptr::null(), 1, 0, std::ptr::null());
            if event.is_null() {
                return None;
            }
            let mut ov = Overlapped { internal: 0, internal_high: 0, offset: 0, event };
            let mut n = 0u32;
            ReadFile(self.0, buf.as_mut_ptr().cast(), REPORT_LEN as u32, std::ptr::null_mut(), &mut ov);
            if WaitForSingleObject(event, QUERY_TIMEOUT_MS) != 0 {
                CancelIoEx(self.0, &mut ov);
            }
            let ok = GetOverlappedResult(self.0, &mut ov, &mut n, 1) != 0;
            CloseHandle(event);
            // Byte 0 is the report ID (0); byte 1 is the answer.
            (ok && n >= 2).then(|| buf[1])
        }
    }
}

/// Lists the device paths of all present HID interfaces.
fn hid_paths() -> Vec<String> {
    let mut out = Vec::new();
    unsafe {
        let mut guid = std::mem::zeroed::<Guid>();
        HidD_GetHidGuid(&mut guid);
        let set = SetupDiGetClassDevsW(&guid, std::ptr::null(), std::ptr::null_mut(), DIGCF_PRESENT | DIGCF_DEVICEINTERFACE);
        if set == INVALID_HANDLE {
            return out;
        }
        let mut i = 0;
        loop {
            let mut data = SpDeviceInterfaceData {
                cb_size: std::mem::size_of::<SpDeviceInterfaceData>() as u32,
                class_guid: guid,
                flags: 0,
                reserved: 0,
            };
            if SetupDiEnumDeviceInterfaces(set, std::ptr::null(), &guid, i, &mut data) == 0 {
                break;
            }
            i += 1;
            let mut need = 0u32;
            SetupDiGetDeviceInterfaceDetailW(set, &data, std::ptr::null_mut(), 0, &mut need, std::ptr::null_mut());
            if need < 8 {
                continue;
            }
            // SP_DEVICE_INTERFACE_DETAIL_DATA_W: u32 cbSize, then the UTF-16 path. cbSize is 8 on 64-bit.
            let mut detail = vec![0u8; need as usize + 2];
            let cb_size: u32 = if cfg!(target_pointer_width = "64") { 8 } else { 6 };
            detail[..4].copy_from_slice(&cb_size.to_ne_bytes());
            if SetupDiGetDeviceInterfaceDetailW(set, &data, detail.as_mut_ptr(), need, std::ptr::null_mut(), std::ptr::null_mut()) == 0 {
                continue;
            }
            let wide: Vec<u16> = detail[4..].chunks_exact(2).map(|c| u16::from_ne_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
            out.push(String::from_utf16_lossy(&wide));
        }
        SetupDiDestroyDeviceInfoList(set);
    }
    out
}
