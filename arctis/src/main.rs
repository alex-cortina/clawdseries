//! arctis: a tiny settings app for the SteelSeries Arctis Pro Wireless base station. No GG needed.
//!
//!   arctis.exe           opens the settings window (and the tray icon); a second launch just shows it
//!   arctis.exe --tray    starts hidden in the tray (used by "Start with Windows")
//!   arctis.exe --quit    asks the running copy to quit cleanly (gives the base station screen back)
//!   arctis.exe --enable-startup / --disable-startup   turns "Start with Windows" on or off, then exits
//!   arctis.exe --apply   sends the saved settings with no window, then exits (for startup)
//!   arctis.exe --factory saves GG's factory defaults as your settings and sends them, then exits
//!   arctis.exe --track   no window; times the headset battery in the background (one copy at most)
//!
//! Protocol sources: Sapd/HeadsetControl and loteran/Arctis-Sound-Manager.
//! Every command is an HID Output report on interface 0 of USB 1038:1290:
//!   [report id 0x00] [cmd] [0xAA] [value] ... zero padding to 33 bytes. `90 AA` saves.

#![windows_subsystem = "windows"]

mod audio;
mod battery;
mod hid;
mod logo;
mod oled;
mod settings;
mod startup;
mod ui;

#[link(name = "kernel32")]
extern "system" {
    fn CreateMutexW(sa: *const std::ffi::c_void, owner: i32, name: *const u16) -> *mut std::ffi::c_void;
    fn GetLastError() -> u32;
}


/// Takes a named mutex; false when another copy already holds it.
fn first_copy(name: &str) -> bool {
    let name: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    let m = unsafe { CreateMutexW(std::ptr::null(), 1, name.as_ptr()) };
    !m.is_null() && unsafe { GetLastError() } != 183 // ERROR_ALREADY_EXISTS
}

fn main() {
    if std::env::args().any(|a| a == "--sound-check") {
        // Writes the default output's peak level 4 times a second for 10 s (arctis-sound.txt next to the .exe).
        let mut out = String::new();
        let m = audio::Meter::open();
        out += &format!("meter opened: {}\n", m.is_some());
        for i in 0..40 {
            out += &format!("{:>5.2} s  peak {:?}\n", i as f64 / 4.0, m.as_ref().and_then(|m| m.peak()));
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
        for (pid, peak) in audio::sessions().unwrap_or_default() {
            out += &format!("app pid {pid}  peak {peak}\n");
        }
        let path = std::env::current_exe().unwrap().with_file_name("arctis-sound.txt");
        let _ = std::fs::write(path, out);
        return;
    }    if std::env::args().any(|a| a == "--oled-preview") {
        oled::preview(); // writes arctis-oled-preview.txt next to the .exe (for checking the design)
        return;
    }
    for (flag, on) in [("--enable-startup", true), ("--disable-startup", false)] {
        if std::env::args().any(|a| a == flag) {
            std::process::exit(if startup::set(on) { 0 } else { 1 });
        }
    }
    if std::env::args().any(|a| a == "--track") {
        // One tracker at most; the tray app counts as one too.
        if !first_copy("clawdseries-battery-tracker") {
            return;
        }
        battery::track_forever();
    }
    if std::env::args().any(|a| a == "--apply") {
        let ok = settings::Settings::load().apply().is_ok();
        std::process::exit(if ok { 0 } else { 1 });
    }
    if std::env::args().any(|a| a == "--factory") {
        // Saves GG's factory defaults as your settings and sends them to the base station.
        let s = settings::Settings::default();
        let ok = s.save().is_ok() && s.apply().is_ok();
        std::process::exit(if ok { 0 } else { 1 });
    }
    if std::env::args().any(|a| a == "--quit") {
        ui::signal_quit();
        return;
    }
    // One app at most. A second launch shows the running copy's window and quits.
    if !first_copy("clawdseries-app") {
        if !std::env::args().any(|a| a == "--tray") {
            ui::signal_show(); // the running copy opens its window
        }
        return;
    }
    // The app polls the battery itself, so it also holds the tracker slot.
    first_copy("clawdseries-battery-tracker");
    ui::run(std::env::args().any(|a| a == "--tray"));
}
