//! Windows "Audio enhancements" for the Arctis Game output. On, Windows runs the DTS Headphone:X
//! effect that GG installed on this output; off, the sound is unprocessed.
//! Uses the undocumented IPolicyConfig interface (what the Sound control panel uses). No admin needed.

use std::ffi::c_void;

/// Endpoint id of "Headphones (Arctis Pro Wireless Game)" on this PC.
const GAME: &str = "{0.0.0.00000000}.{DB099035-E650-42B6-B70E-734176D090EE}";

#[repr(C)]
struct Guid(u32, u16, u16, [u8; 8]);

#[repr(C)]
struct PropertyKey {
    fmtid: Guid,
    pid: u32,
}

/// PROPVARIANT, 24 bytes on 64-bit; we only use VT_UI4.
#[repr(C)]
struct PropVariant {
    vt: u16,
    r1: u16,
    r2: u16,
    r3: u16,
    val: u32,
    pad: [u32; 3],
}

const CLSID_POLICY_CONFIG: Guid = Guid(0x870af99c, 0x171d, 0x4f9e, [0xaf, 0x0d, 0xe6, 0x3d, 0xf4, 0x0c, 0x2b, 0xc9]);
const IID_POLICY_CONFIG: Guid = Guid(0xf8679f50, 0x850a, 0x41cf, [0x9c, 0x72, 0x43, 0x0f, 0x29, 0x02, 0x90, 0xc8]);
// PKEY_AudioEndpoint_Disable_SysFx: 1 = enhancements off.
const DISABLE_SYSFX: PropertyKey = PropertyKey {
    fmtid: Guid(0x1da5d803, 0xd492, 0x4edd, [0x8c, 0x23, 0xe0, 0xc0, 0xff, 0xee, 0x7f, 0x0e]),
    pid: 5,
};

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(reserved: *mut c_void, flags: u32) -> i32;
    fn CoCreateInstance(clsid: *const Guid, outer: *mut c_void, ctx: u32, iid: *const Guid, out: *mut *mut c_void) -> i32;
    fn PropVariantClear(pv: *mut PropVariant) -> i32;
}

type GetProp = unsafe extern "system" fn(*mut c_void, *const u16, i32, *const PropertyKey, *mut PropVariant) -> i32;
type SetProp = unsafe extern "system" fn(*mut c_void, *const u16, i32, *const PropertyKey, *const PropVariant) -> i32;
type Release = unsafe extern "system" fn(*mut c_void) -> u32;

/// Runs `f` with the IPolicyConfig object and its vtable.
fn with_policy<T>(f: impl FnOnce(*mut c_void, *const usize) -> Result<T, String>) -> Result<T, String> {
    unsafe {
        CoInitializeEx(std::ptr::null_mut(), 0x2); // apartment-threaded; harmless if already initialized
        let mut obj: *mut c_void = std::ptr::null_mut();
        let hr = CoCreateInstance(&CLSID_POLICY_CONFIG, std::ptr::null_mut(), 0x17, &IID_POLICY_CONFIG, &mut obj);
        if hr < 0 || obj.is_null() {
            return Err(format!("audio policy unavailable (0x{hr:08X})"));
        }
        let vtbl = *(obj as *const *const usize);
        let out = f(obj, vtbl);
        let release: Release = std::mem::transmute(*vtbl.add(2));
        release(obj);
        out
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// True when DTS (Windows audio enhancements) is on for the Game output.
pub fn dts_on() -> Result<bool, String> {
    with_policy(|obj, vtbl| unsafe {
        let get: GetProp = std::mem::transmute(*vtbl.add(11));
        let mut pv: PropVariant = std::mem::zeroed();
        let hr = get(obj, wide(GAME).as_ptr(), 1, &DISABLE_SYSFX, &mut pv);
        let disabled = hr >= 0 && pv.vt == 19 && pv.val == 1;
        PropVariantClear(&mut pv);
        if hr < 0 { Err(format!("read failed (0x{hr:08X})")) } else { Ok(!disabled) }
    })
}

/// Turns DTS (Windows audio enhancements) on or off for the Game output.
pub fn set_dts(on: bool) -> Result<(), String> {
    with_policy(|obj, vtbl| unsafe {
        let set: SetProp = std::mem::transmute(*vtbl.add(12));
        let pv = PropVariant { vt: 19, r1: 0, r2: 0, r3: 0, val: if on { 0 } else { 1 }, pad: [0; 3] };
        let hr = set(obj, wide(GAME).as_ptr(), 1, &DISABLE_SYSFX, &pv);
        if hr < 0 { Err(format!("DTS switch failed (0x{hr:08X})")) } else { Ok(()) }
    })
}

// ---------- sound meter (is the PC playing anything?) ----------

const CLSID_MM_ENUMERATOR: Guid = Guid(0xBCDE0395, 0xE52F, 0x467C, [0x8E, 0x3D, 0xC4, 0x57, 0x92, 0x91, 0x69, 0x2E]);
const IID_MM_ENUMERATOR: Guid = Guid(0xA95664D2, 0x9614, 0x4F35, [0xA7, 0x46, 0xDE, 0x8D, 0xB6, 0x36, 0x17, 0xE6]);
const IID_AUDIO_METER: Guid = Guid(0xC02216F6, 0x8C67, 0x4B5B, [0x9D, 0x00, 0xD0, 0x08, 0xE7, 0x3E, 0x00, 0x64]);

/// The peak meter of the default output (what the Windows volume mixer shows). Read-only.
pub struct Meter(*mut c_void);

impl Meter {
    pub fn open() -> Option<Meter> {
        type GetDefault = unsafe extern "system" fn(*mut c_void, i32, i32, *mut *mut c_void) -> i32;
        type Activate = unsafe extern "system" fn(*mut c_void, *const Guid, u32, *mut c_void, *mut *mut c_void) -> i32;
        unsafe {
            CoInitializeEx(std::ptr::null_mut(), 0x0); // this thread: multithreaded
            let mut en: *mut c_void = std::ptr::null_mut();
            if CoCreateInstance(&CLSID_MM_ENUMERATOR, std::ptr::null_mut(), 0x17, &IID_MM_ENUMERATOR, &mut en) < 0 || en.is_null() {
                return None;
            }
            let vt = *(en as *const *const usize);
            let get: GetDefault = std::mem::transmute(*vt.add(4));
            let mut dev: *mut c_void = std::ptr::null_mut();
            let hr = get(en, 0, 1, &mut dev); // render, multimedia
            let release: Release = std::mem::transmute(*vt.add(2));
            release(en);
            if hr < 0 || dev.is_null() {
                return None;
            }
            let dvt = *(dev as *const *const usize);
            let activate: Activate = std::mem::transmute(*dvt.add(3));
            let mut meter: *mut c_void = std::ptr::null_mut();
            let hr = activate(dev, &IID_AUDIO_METER, 0x17, std::ptr::null_mut(), &mut meter);
            let release: Release = std::mem::transmute(*dvt.add(2));
            release(dev);
            if hr < 0 || meter.is_null() {
                return None;
            }
            Some(Meter(meter))
        }
    }

    /// Loudest sample right now, 0.0 (silent) .. 1.0.
    pub fn peak(&self) -> Option<f32> {
        type GetPeak = unsafe extern "system" fn(*mut c_void, *mut f32) -> i32;
        unsafe {
            let vt = *(self.0 as *const *const usize);
            let get: GetPeak = std::mem::transmute(*vt.add(3));
            let mut v = 0.0f32;
            (get(self.0, &mut v) >= 0).then_some(v)
        }
    }
}

impl Drop for Meter {
    fn drop(&mut self) {
        unsafe {
            let vt = *(self.0 as *const *const usize);
            let release: Release = std::mem::transmute(*vt.add(2));
            release(self.0);
        }
    }
}
const IID_SESSION_MANAGER2: Guid = Guid(0x77AA99A0, 0x1BD6, 0x484F, [0x8B, 0xC7, 0x2C, 0x65, 0x4C, 0x9A, 0x9B, 0x6F]);
const IID_SESSION_CONTROL2: Guid = Guid(0xBFB7FF88, 0x7239, 0x4FC9, [0x8F, 0xA2, 0x07, 0xC9, 0x50, 0xBE, 0x9C, 0x6D]);

/// Every app playing on the default output: (process id, peak now; process 0 = Windows system sounds).
pub fn sessions() -> Option<Vec<(u32, f32)>> {
    type GetDefault = unsafe extern "system" fn(*mut c_void, i32, i32, *mut *mut c_void) -> i32;
    type Activate = unsafe extern "system" fn(*mut c_void, *const Guid, u32, *mut c_void, *mut *mut c_void) -> i32;
    type GetEnum = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32;
    type GetCount = unsafe extern "system" fn(*mut c_void, *mut i32) -> i32;
    type GetSession = unsafe extern "system" fn(*mut c_void, i32, *mut *mut c_void) -> i32;
    type Qi = unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32;
    type GetPid = unsafe extern "system" fn(*mut c_void, *mut u32) -> i32;
    type GetPeak = unsafe extern "system" fn(*mut c_void, *mut f32) -> i32;
    let mut out = Vec::new();
    unsafe {
        let vt = |o: *mut c_void| *(o as *const *const usize);
        let rel = |o: *mut c_void| {
            let r: Release = std::mem::transmute(*vt(o).add(2));
            r(o);
        };
        CoInitializeEx(std::ptr::null_mut(), 0x0);
        let mut en: *mut c_void = std::ptr::null_mut();
        if CoCreateInstance(&CLSID_MM_ENUMERATOR, std::ptr::null_mut(), 0x17, &IID_MM_ENUMERATOR, &mut en) < 0 {
            return None;
        }
        let mut dev: *mut c_void = std::ptr::null_mut();
        let ok = (std::mem::transmute::<usize, GetDefault>(*vt(en).add(4)))(en, 0, 1, &mut dev) >= 0;
        rel(en);
        if !ok {
            return None;
        }
        let mut mgr: *mut c_void = std::ptr::null_mut();
        let ok = (std::mem::transmute::<usize, Activate>(*vt(dev).add(3)))(dev, &IID_SESSION_MANAGER2, 0x17, std::ptr::null_mut(), &mut mgr) >= 0;
        rel(dev);
        if !ok {
            return None;
        }
        let mut list: *mut c_void = std::ptr::null_mut();
        let ok = (std::mem::transmute::<usize, GetEnum>(*vt(mgr).add(5)))(mgr, &mut list) >= 0;
        rel(mgr);
        if !ok {
            return None;
        }
        let mut n = 0;
        (std::mem::transmute::<usize, GetCount>(*vt(list).add(3)))(list, &mut n);
        for i in 0..n {
            let mut ctl: *mut c_void = std::ptr::null_mut();
            if (std::mem::transmute::<usize, GetSession>(*vt(list).add(4)))(list, i, &mut ctl) < 0 {
                continue;
            }
            let qi: Qi = std::mem::transmute(*vt(ctl).add(0));
            let (mut c2, mut meter): (*mut c_void, *mut c_void) = (std::ptr::null_mut(), std::ptr::null_mut());
            let mut pid = 0;
            if qi(ctl, &IID_SESSION_CONTROL2, &mut c2) >= 0 {
                (std::mem::transmute::<usize, GetPid>(*vt(c2).add(14)))(c2, &mut pid);
                rel(c2);
            }
            let mut peak = -1.0;
            if qi(ctl, &IID_AUDIO_METER, &mut meter) >= 0 {
                (std::mem::transmute::<usize, GetPeak>(*vt(meter).add(3)))(meter, &mut peak);
                rel(meter);
            }
            rel(ctl);
            out.push((pid, peak));
        }
        rel(list);
    }
    Some(out)
}
