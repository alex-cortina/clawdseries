//! The base station settings: defaults, a plain-text file next to the .exe, and sending them over USB.
//!
//! The 10 settings below are the full list SteelSeries GG keeps for the Arctis Pro Wireless base
//! station (GG\apps\engine\configurationMigrations\arctis-pro-wireless.migration). The defaults are
//! GG's factory values from that file.

use crate::hid;
use std::path::PathBuf;

#[derive(Clone, PartialEq)]
pub struct Settings {
    pub sidetone: u8,             // 0 = off ... 9 = max                       GG: sidetone
    pub auto_off_min: u8,         // 0 (never), 10, 20, 30, 60, 90             GG: off_time
    pub mic_led: u8,              // 0 ... 10                                  GG: mute_mic_brightness
    pub volume_limiter: bool,     //                                           GG: volume_limiter
    pub bt_auto_start: bool,      //                                           GG: bt_startup_mode
    pub bt_mute_in_calls: bool,   //                                           GG: bt_gamemute_pref
    pub screen_brightness: u8,    // 0 ... 10                                  GG: oled_brightness
    pub screensaver: u8,          // 0 = dim, 1 = screen off, 2 = screensaver  GG: screensaver_mode
    pub screensaver_after_s: u16, // 30 ... 600, in 30 s steps                 GG: display_timeout
    pub eq_preset: u8,            // 0..6 (see EQ_NAMES), or EQ_KEEP           GG: equalizer preset
    pub dts: bool,                // Windows audio enhancements (DTS Headphone:X) on the Game output
}

/// Equalizer presets as the base station menu names them (mapped by hand: 7 and up do nothing).
/// 6 is the base station's custom slot ("Profile 1" in its menu), holding the Clawd Tune curve.
pub const EQ_NAMES: [&str; 7] = ["Balanced", "Immersion", "Performance", "Entertainment", "Music", "Voice", "Clawd"];

/// Equalizer value meaning "don't send; keep what the base station menu has".
pub const EQ_KEEP: u8 = 255;

impl Default for Settings {
    /// GG's factory defaults.
    fn default() -> Self {
        Settings {
            sidetone: 0,
            auto_off_min: 30,
            mic_led: 9,
            volume_limiter: true,
            bt_auto_start: false,
            bt_mute_in_calls: false,
            screen_brightness: 9,
            screensaver: 0,
            screensaver_after_s: 90,
            eq_preset: 0,
            dts: true,
        }
    }
}

/// Headset auto-off choices, in minutes (0 = never).
pub const AUTO_OFF_CHOICES: [u8; 6] = [0, 10, 20, 30, 60, 90];

fn file_path() -> PathBuf {
    crate::data_file("arctis-settings.txt")
}

impl Settings {
    /// Loads the settings file. Missing file or unknown lines fall back to the defaults.
    pub fn load() -> Settings {
        Settings::parse(&std::fs::read_to_string(file_path()).unwrap_or_default())
    }

    /// Parses `key = value` lines (or `;`-separated pairs). Unknown keys keep their defaults.
    pub fn parse(text: &str) -> Settings {
        let mut s = Settings::default();
        for line in text.split(['\n', ';']) {
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            let n = v.parse::<u16>().ok();
            let b = v == "true";
            match (k, n) {
                ("sidetone", Some(n)) => s.sidetone = n.min(9) as u8,
                ("auto_off_min", Some(n)) if AUTO_OFF_CHOICES.contains(&(n as u8)) => s.auto_off_min = n as u8,
                ("mic_led", Some(n)) => s.mic_led = n.min(10) as u8,
                ("volume_limiter", _) => s.volume_limiter = b,
                ("bt_auto_start", _) => s.bt_auto_start = b,
                ("bt_mute_in_calls", _) => s.bt_mute_in_calls = b,
                ("screen_brightness", Some(n)) => s.screen_brightness = n.min(10) as u8,
                ("screensaver", Some(n)) => s.screensaver = n.min(2) as u8,
                ("screensaver_after_s", Some(n)) => s.screensaver_after_s = snap_30(n),
                ("eq_preset", Some(n)) if (n as usize) < EQ_NAMES.len() || n == EQ_KEEP as u16 => s.eq_preset = n as u8,
                ("dts", _) => s.dts = b,
                _ => {}
            }
        }
        s
    }

    fn fields(&self) -> [(&'static str, String); 11] {
        [
            ("sidetone", self.sidetone.to_string()),
            ("auto_off_min", self.auto_off_min.to_string()),
            ("mic_led", self.mic_led.to_string()),
            ("volume_limiter", self.volume_limiter.to_string()),
            ("bt_auto_start", self.bt_auto_start.to_string()),
            ("bt_mute_in_calls", self.bt_mute_in_calls.to_string()),
            ("screen_brightness", self.screen_brightness.to_string()),
            ("screensaver", self.screensaver.to_string()),
            ("screensaver_after_s", self.screensaver_after_s.to_string()),
            ("eq_preset", self.eq_preset.to_string()),
            ("dts", self.dts.to_string()),
        ]
    }

    pub fn save(&self) -> std::io::Result<()> {
        let text: String = self.fields().iter().map(|(k, v)| format!("{k} = {v}\n")).collect();
        std::fs::write(file_path(), text)
    }

    /// The settings as a JSON object, for the window's page.
    pub fn to_json(&self) -> String {
        let body: Vec<String> = self.fields().iter().map(|(k, v)| format!("\"{k}\":{v}")).collect();
        format!("{{{}}}", body.join(","))
    }

    /// Sends every setting, then `90 AA` (save in the base station). Returns one line per step.
    pub fn apply(&self) -> Result<Vec<String>, String> {
        self.apply_changes(None)
    }

    /// Sends only the settings that differ from `prev` (all of them when `prev` is None),
    /// then `90 AA` if anything was sent to the base station.
    pub fn apply_changes(&self, prev: Option<&Settings>) -> Result<Vec<String>, String> {
        let p = prev.map(|p| p.steps());
        let steps: Vec<(&str, u8, u8)> = self.steps().into_iter().filter(|s| p.as_ref().is_none_or(|p| !p.contains(s))).collect();
        let mut log = Vec::new();
        let mut failed = false;
        if !steps.is_empty() {
            let _io = hid::lock();
            let dev = hid::open_base().map_err(|e| format!("Base station not found: {e}"))?;
            for (name, cmd, value) in steps {
                match dev.command(&[cmd, 0xAA, value]) {
                    Ok(()) => log.push(format!("ok    {name} = {value}")),
                    Err(e) => {
                        log.push(format!("FAIL  {name}: {e}"));
                        failed = true;
                    }
                }
                // GG spaces commands at least 35 ms apart on this firmware.
                std::thread::sleep(std::time::Duration::from_millis(40));
            }
            match dev.command(&[0x90, 0xAA]) {
                Ok(()) => log.push("ok    Saved".into()),
                Err(e) => {
                    log.push(format!("FAIL  Save: {e}"));
                    failed = true;
                }
            }
        }
        // Windows side: DTS Headphone:X on the Game output. Only switch it when it differs,
        // so an unchanged setting never restarts the audio effect.
        if crate::audio::dts_on().ok() != Some(self.dts) {
            match crate::audio::set_dts(self.dts) {
                Ok(()) => log.push(format!("ok    DTS = {}", self.dts)),
                Err(e) => {
                    log.push(format!("FAIL  DTS: {e}"));
                    failed = true;
                }
            }
        }
        if failed {
            Err(log.join("\n"))
        } else {
            Ok(log)
        }
    }

    /// The base station commands for these settings: (name, command, value).
    fn steps(&self) -> Vec<(&'static str, u8, u8)> {
        [
            ("Sidetone", 0x39, self.sidetone.min(9)),
            ("Auto-off", 0x3C, self.auto_off_min / 10),
            ("Mic LED", 0x3E, self.mic_led.min(10)),
            ("Volume limiter", 0x27, self.volume_limiter as u8),
            ("Bluetooth auto-start", 0x62, self.bt_auto_start as u8),
            ("Bluetooth mute in calls", 0x63, self.bt_mute_in_calls as u8),
            ("Screen brightness", 0x85, self.screen_brightness.min(10)),
            ("Screensaver mode", 0x89, self.screensaver.min(2)),
            // Tens of seconds; the base station only uses 30 s steps (tested: 500 s became 510 s).
            ("Screensaver after", 0x60, (snap_30(self.screensaver_after_s) / 10) as u8),
            ("Equalizer preset", 0x2E, self.eq_preset),
        ]
        .into_iter()
        .filter(|&(_, cmd, v)| !(cmd == 0x2E && v == EQ_KEEP))
        .collect()
    }
}

/// Rounds up to the next 30 s step, within 30 ... 600.
pub fn snap_30(s: u16) -> u16 {
    (s.div_ceil(30) * 30).clamp(30, 600)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The exact bytes sent to the base station. Only verified commands may be sent,
    /// so any change here must be on purpose.
    #[test]
    fn command_bytes_are_unchanged() {
        let cmds = |s: &Settings| s.steps().into_iter().map(|(_, c, v)| (c, v)).collect::<Vec<_>>();
        assert_eq!(
            cmds(&Settings::default()),
            [(0x39, 0), (0x3C, 3), (0x3E, 9), (0x27, 1), (0x62, 0), (0x63, 0), (0x85, 9), (0x89, 0), (0x60, 9), (0x2E, 0)]
        );
        let custom = Settings {
            sidetone: 5,
            auto_off_min: 90,
            mic_led: 10,
            volume_limiter: false,
            bt_auto_start: true,
            bt_mute_in_calls: true,
            screen_brightness: 10,
            screensaver: 2,
            screensaver_after_s: 600,
            eq_preset: 6,
            dts: false,
        };
        assert_eq!(
            cmds(&custom),
            [(0x39, 5), (0x3C, 9), (0x3E, 10), (0x27, 0), (0x62, 1), (0x63, 1), (0x85, 10), (0x89, 2), (0x60, 60), (0x2E, 6)]
        );
        // "Keep (menu)" sends no equalizer command at all.
        let keep = Settings { eq_preset: EQ_KEEP, ..Settings::default() };
        assert!(cmds(&keep).iter().all(|&(c, _)| c != 0x2E));
    }

    #[test]
    fn settings_file_round_trip() {
        let s = Settings { sidetone: 4, auto_off_min: 60, screensaver_after_s: 500, eq_preset: 3, dts: false, ..Settings::default() };
        let text: String = s.fields().iter().map(|(k, v)| format!("{k} = {v}\n")).collect();
        let back = Settings::parse(&text);
        assert!(back == Settings { screensaver_after_s: 510, ..s });
    }
}
