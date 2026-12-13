//! Windows audio, through COM with no crates:
//! - DTS Headphone:X: the "Audio enhancements" switch of the Arctis Game output. On, Windows runs the
//!   DTS effect that GG installed on this output; off, the sound is unprocessed. Uses the undocumented
//!   IPolicyConfig interface (what the Sound control panel uses). No admin needed.
//! - Sound meters: is an app playing sound right now? (Clawd on the base station screen sleeps when not.)
//!
//! COM methods are called by their index in the object's vtable (0 = QueryInterface, 2 = Release).

use std::ffi::c_void;

/// Endpoint id of "Headphones (Arctis Pro Wireless Game)". Windows gives each PC its own id.
const GAME: &str = "{0.0.0.00000000}.{DB099035-E650-42B6-B70E-734176D090EE}";

#[repr(C)]
struct Guid(u32, u16, u16, [u8; 8]);

#[repr(C)]
struct PropertyKey {
    fmtid: Guid,
    pid: u32,
}

/// PROPVARIANT, 24 bytes on 64-bit; only VT_UI4 is used here.
#[repr(C)]
struct PropVariant {
    vt: u16,
    r1: u16,
    r2: u16,
    r3: u16,
    val: u32,
    pad: [u32; 3],
}

const VT_UI4: u16 = 19;
const CLSCTX_ALL: u32 = 0x17;
const COINIT_MULTITHREADED: u32 = 0x0;
const COINIT_APARTMENTTHREADED: u32 = 0x2;

const CLSID_POLICY_CONFIG: Guid = Guid(0x870af99c, 0x171d, 0x4f9e, [0xaf, 0x0d, 0xe6, 0x3d, 0xf4, 0x0c, 0x2b, 0xc9]);
const IID_POLICY_CONFIG: Guid = Guid(0xf8679f50, 0x850a, 0x41cf, [0x9c, 0x72, 0x43, 0x0f, 0x29, 0x02, 0x90, 0xc8]);
/// PKEY_AudioEndpoint_Disable_SysFx: 1 = enhancements off.
const DISABLE_SYSFX: PropertyKey =
    PropertyKey { fmtid: Guid(0x1da5d803, 0xd492, 0x4edd, [0x8c, 0x23, 0xe0, 0xc0, 0xff, 0xee, 0x7f, 0x0e]), pid: 5 };

const CLSID_MM_ENUMERATOR: Guid = Guid(0xBCDE0395, 0xE52F, 0x467C, [0x8E, 0x3D, 0xC4, 0x57, 0x92, 0x91, 0x69, 0x2E]);
const IID_MM_ENUMERATOR: Guid = Guid(0xA95664D2, 0x9614, 0x4F35, [0xA7, 0x46, 0xDE, 0x8D, 0xB6, 0x36, 0x17, 0xE6]);
const IID_AUDIO_METER: Guid = Guid(0xC02216F6, 0x8C67, 0x4B5B, [0x9D, 0x00, 0xD0, 0x08, 0xE7, 0x3E, 0x00, 0x64]);
const IID_SESSION_MANAGER2: Guid = Guid(0x77AA99A0, 0x1BD6, 0x484F, [0x8B, 0xC7, 0x2C, 0x65, 0x4C, 0x9A, 0x9B, 0x6F]);
const IID_SESSION_CONTROL2: Guid = Guid(0xBFB7FF88, 0x7239, 0x4FC9, [0x8F, 0xA2, 0x07, 0xC9, 0x50, 0xBE, 0x9C, 0x6D]);

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(reserved: *mut c_void, flags: u32) -> i32;
    fn CoCreateInstance(clsid: *const Guid, outer: *mut c_void, ctx: u32, iid: *const Guid, out: *mut *mut c_void) -> i32;
    fn PropVariantClear(pv: *mut PropVariant) -> i32;
}

type Obj = *mut c_void;
type QueryInterface = unsafe extern "system" fn(Obj, *const Guid, *mut Obj) -> i32;
type Release = unsafe extern "system" fn(Obj) -> u32;
type GetProp = unsafe extern "system" fn(Obj, *const u16, i32, *const PropertyKey, *mut PropVariant) -> i32;
type SetProp = unsafe extern "system" fn(Obj, *const u16, i32, *const PropertyKey, *const PropVariant) -> i32;
type GetDefaultEndpoint = unsafe extern "system" fn(Obj, i32, i32, *mut Obj) -> i32;
type Activate = unsafe extern "system" fn(Obj, *const Guid, u32, *mut c_void, *mut Obj) -> i32;
type GetObj = unsafe extern "system" fn(Obj, *mut Obj) -> i32;
type GetCount = unsafe extern "system" fn(Obj, *mut i32) -> i32;
type GetSession = unsafe extern "system" fn(Obj, i32, *mut Obj) -> i32;
type GetPid = unsafe extern "system" fn(Obj, *mut u32) -> i32;
type GetPeak = unsafe extern "system" fn(Obj, *mut f32) -> i32;

/// The COM method at `index` in `obj`'s vtable, as the function type `F`.
unsafe fn method<F>(obj: Obj, index: usize) -> F {
    let vtable = *(obj as *const *const usize);
    std::mem::transmute_copy(&*vtable.add(index))
}

unsafe fn release(obj: Obj) {
    method::<Release>(obj, 2)(obj);
}

// ---------- DTS Headphone:X ----------

/// Runs `f` with the IPolicyConfig object.
fn with_policy<T>(f: impl FnOnce(Obj) -> Result<T, String>) -> Result<T, String> {
    unsafe {
        CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED); // harmless if already initialized
        let mut obj: Obj = std::ptr::null_mut();
        let hr = CoCreateInstance(&CLSID_POLICY_CONFIG, std::ptr::null_mut(), CLSCTX_ALL, &IID_POLICY_CONFIG, &mut obj);
        if hr < 0 || obj.is_null() {
            return Err(format!("audio policy unavailable (0x{hr:08X})"));
        }
        let out = f(obj);
        release(obj);
        out
    }
}

/// True when DTS (Windows audio enhancements) is on for the Game output.
pub fn dts_on() -> Result<bool, String> {
    with_policy(|obj| unsafe {
        let mut pv: PropVariant = std::mem::zeroed();
        let hr = method::<GetProp>(obj, 11)(obj, crate::win::wide(GAME).as_ptr(), 1, &DISABLE_SYSFX, &mut pv);
        let disabled = hr >= 0 && pv.vt == VT_UI4 && pv.val == 1;
        PropVariantClear(&mut pv);
        if hr < 0 {
            Err(format!("read failed (0x{hr:08X})"))
        } else {
            Ok(!disabled)
        }
    })
}

/// Turns DTS (Windows audio enhancements) on or off for the Game output.
pub fn set_dts(on: bool) -> Result<(), String> {
    with_policy(|obj| unsafe {
        let pv = PropVariant { vt: VT_UI4, r1: 0, r2: 0, r3: 0, val: if on { 0 } else { 1 }, pad: [0; 3] };
        let hr = method::<SetProp>(obj, 12)(obj, crate::win::wide(GAME).as_ptr(), 1, &DISABLE_SYSFX, &pv);
        if hr < 0 {
            Err(format!("DTS switch failed (0x{hr:08X})"))
        } else {
            Ok(())
        }
    })
}

// ---------- sound meters (is the PC playing anything?) ----------

/// Activates the interface `iid` on the default output (render, multimedia). Read-only.
unsafe fn activate_on_default_output(iid: &Guid) -> Option<Obj> {
    CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED);
    let mut enumerator: Obj = std::ptr::null_mut();
    if CoCreateInstance(&CLSID_MM_ENUMERATOR, std::ptr::null_mut(), CLSCTX_ALL, &IID_MM_ENUMERATOR, &mut enumerator) < 0
        || enumerator.is_null()
    {
        return None;
    }
    let mut device: Obj = std::ptr::null_mut();
    let hr = method::<GetDefaultEndpoint>(enumerator, 4)(enumerator, 0, 1, &mut device);
    release(enumerator);
    if hr < 0 || device.is_null() {
        return None;
    }
    let mut out: Obj = std::ptr::null_mut();
    let hr = method::<Activate>(device, 3)(device, iid, CLSCTX_ALL, std::ptr::null_mut(), &mut out);
    release(device);
    (hr >= 0 && !out.is_null()).then_some(out)
}

/// The peak meter of the default output (what the Windows volume mixer shows).
pub struct Meter(Obj);

impl Meter {
    pub fn open() -> Option<Meter> {
        unsafe { activate_on_default_output(&IID_AUDIO_METER).map(Meter) }
    }

    /// Loudest sample right now, 0.0 (silent) .. 1.0.
    pub fn peak(&self) -> Option<f32> {
        let mut v = 0.0f32;
        let hr = unsafe { method::<GetPeak>(self.0, 3)(self.0, &mut v) };
        (hr >= 0).then_some(v)
    }
}

impl Drop for Meter {
    fn drop(&mut self) {
        unsafe { release(self.0) };
    }
}

/// Every app playing on the default output: (process id, peak now). Process 0 = Windows system sounds.
pub fn sessions() -> Option<Vec<(u32, f32)>> {
    let mut out = Vec::new();
    unsafe {
        let manager = activate_on_default_output(&IID_SESSION_MANAGER2)?;
        let mut list: Obj = std::ptr::null_mut();
        let hr = method::<GetObj>(manager, 5)(manager, &mut list); // GetSessionEnumerator
        release(manager);
        if hr < 0 {
            return None;
        }
        let mut count = 0;
        method::<GetCount>(list, 3)(list, &mut count);
        for i in 0..count {
            let mut control: Obj = std::ptr::null_mut();
            if method::<GetSession>(list, 4)(list, i, &mut control) < 0 {
                continue;
            }
            let query = method::<QueryInterface>(control, 0);
            let mut pid = 0;
            let mut control2: Obj = std::ptr::null_mut();
            if query(control, &IID_SESSION_CONTROL2, &mut control2) >= 0 {
                method::<GetPid>(control2, 14)(control2, &mut pid);
                release(control2);
            }
            let mut peak = -1.0;
            let mut meter: Obj = std::ptr::null_mut();
            if query(control, &IID_AUDIO_METER, &mut meter) >= 0 {
                method::<GetPeak>(meter, 3)(meter, &mut peak);
                release(meter);
            }
            release(control);
            out.push((pid, peak));
        }
        release(list);
    }
    Some(out)
}
