//! clawdseries: a small tray app for the SteelSeries Arctis Pro Wireless base station. No GG needed.
//! Cargo builds it as `arctis.exe`; it is installed as `clawdseries.exe`.
//!
//!   clawdseries.exe                    opens the settings window and the tray icon; a second launch shows the window
//!   clawdseries.exe --tray             starts hidden in the tray (used by "Start with Windows")
//!   clawdseries.exe --quit             asks the running copy to quit cleanly (gives the base station screen back)
//!   clawdseries.exe --enable-startup   turns "Start with Windows" on, then exits
//!   clawdseries.exe --disable-startup  turns "Start with Windows" off, then exits
//!   clawdseries.exe --apply            sends the saved settings with no window, then exits
//!   clawdseries.exe --factory          saves GG's factory defaults as your settings and sends them, then exits
//!   clawdseries.exe --track            no window; times the headset battery in the background (one copy at most)
//!   clawdseries.exe --sound-check      test: writes the PC's sound level for 10 s to arctis-sound.txt
//!   clawdseries.exe --oled-preview     test: draws the base station screen frames to arctis-oled-preview.txt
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
mod win;

use std::path::PathBuf;
use std::process::exit;

/// Named mutexes: one window app at most, and one battery tracker at most.
const APP_MUTEX: &str = "clawdseries-app";
const TRACKER_MUTEX: &str = "clawdseries-battery-tracker";

/// A data file next to the .exe. The app keeps these:
///   arctis-settings.txt   the settings (settings.rs)
///   arctis-profiles.json  the preset tabs (written by the page, ui.html)
///   arctis-battery.txt    the learned battery timing (battery.rs)
///   arctis-oled.txt       "on" / "off": Clawd on the base station screen (oled.rs)
pub fn data_file(name: &str) -> PathBuf {
    std::env::current_exe().ok().and_then(|exe| exe.parent().map(|dir| dir.join(name))).unwrap_or_else(|| PathBuf::from(name))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);

    if has("--sound-check") {
        sound_check();
        return;
    }
    if has("--oled-preview") {
        oled::preview();
        return;
    }
    if has("--enable-startup") {
        exit(if startup::set(true) { 0 } else { 1 });
    }
    if has("--disable-startup") {
        exit(if startup::set(false) { 0 } else { 1 });
    }
    if has("--track") {
        // One tracker at most; the window app counts as one too.
        if win::first_copy(TRACKER_MUTEX) {
            battery::track_forever();
        }
        return;
    }
    if has("--apply") {
        let ok = settings::Settings::load().apply().is_ok();
        exit(if ok { 0 } else { 1 });
    }
    if has("--factory") {
        let s = settings::Settings::default();
        let ok = s.save().is_ok() && s.apply().is_ok();
        exit(if ok { 0 } else { 1 });
    }
    if has("--quit") {
        ui::signal_quit();
        return;
    }

    let start_hidden = has("--tray");
    // One app at most. A second launch shows the running copy's window and quits.
    if !win::first_copy(APP_MUTEX) {
        if !start_hidden {
            ui::signal_show();
        }
        return;
    }
    // The app polls the battery itself, so it also holds the tracker slot.
    win::first_copy(TRACKER_MUTEX);
    ui::run(start_hidden);
}

/// `--sound-check`: writes the default output's peak level 4 times a second for 10 s,
/// then the level of every app playing sound.
fn sound_check() {
    let meter = audio::Meter::open();
    let mut out = format!("meter opened: {}\n", meter.is_some());
    for i in 0..40 {
        out += &format!("{:>5.2} s  peak {:?}\n", i as f64 / 4.0, meter.as_ref().and_then(|m| m.peak()));
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    for (pid, peak) in audio::sessions().unwrap_or_default() {
        out += &format!("app pid {pid}  peak {peak}\n");
    }
    let _ = std::fs::write(data_file("arctis-sound.txt"), out);
}
