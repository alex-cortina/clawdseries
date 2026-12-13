//! Battery estimate that learns. The base station only reports 0..4 bars; this times how long each
//! bar lasts (headset-on time only) and guesses the percent inside the current bar.
//!
//! Bar L (1..4) covers (L-1)*25 .. L*25 %. A fresh battery shows 4 bars and starts at 100 %.
//! Each full bar watched from start to end updates that bar's learned length (moving average),
//! so the guess follows the battery as it ages. Both batteries are learned together.
//! Guards: a bar change must hold 60 s (flicker), a bar outside 30 min - 6 h is not learned,
//! a swap teaches only when the spare showed 4 bars for 1 h in the charger, and a short off time
//! with no visible change (maybe a swap) stops the current bar from teaching.
//!
//! State lives in arctis-battery.txt next to the .exe, so the window and the background tracker
//! (`--track`) share it. Time is counted from the file's last poll, so two processes polling
//! never count the same seconds twice.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// Rated life is ~10 h per battery: 2.5 h per bar until something is learned.
const DEFAULT_BAR_S: f64 = 2.5 * 3600.0;
/// A gap longer than this between polls (nothing running, or PC asleep) is not counted,
/// and the bar it happens in is not used for learning.
const MAX_GAP_S: u64 = 180;
/// How much one new measurement moves the learned length (0..1).
const LEARN_RATE: f64 = 0.5;

/// A bar change must hold this long before it counts (the bars can flicker near the edge).
const SETTLE_S: u64 = 60;
/// A measured bar outside this range is a wrong reading, not a real bar: it is not learned.
const MIN_BAR_S: f64 = 30.0 * 60.0;
const MAX_BAR_S: f64 = 6.0 * 3600.0;
/// The spare must show 4 bars this long in the charger before we trust it as full.
const FULL_AFTER_S: u64 = 3600;
/// Headset off for less than this may have been a battery swap.
const SWAP_MAX_S: u64 = 600;

#[derive(Clone, Debug, PartialEq)]
pub struct State {
    /// Learned length of bars 1..4, in headset-on seconds (index 0 unused).
    pub bar_s: [f64; 5],
    /// Number of full bars measured for each bar.
    pub learned: [u32; 5],
    /// Bars we accept as the current level (None = unknown).
    pub level: Option<u8>,
    /// Headset-on seconds spent in the current bar.
    pub in_bar_s: f64,
    /// True when we saw this bar begin and counted it without gaps, so it can teach us.
    pub clean: bool,
    /// Unix time of the last poll.
    pub last_poll: u64,
    /// Headset was on at the last poll (time since an "off" poll is not drain time).
    pub online: bool,
    /// A new bar count seen but not yet held for SETTLE_S: (bars, since, in_bar_s at that time, no gaps since).
    pub pending: Option<(u8, u64, f64, bool)>,
    /// When the headset went off (0 = on), and the spare battery as it was then.
    pub off_since: u64,
    pub off_spare: Option<u8>,
    pub off_spare_full: bool,
    /// Spare battery in the base station: last bars, and since when it shows 4 (0 = not 4).
    pub spare: Option<u8>,
    pub spare_full_since: u64,
}

impl Default for State {
    fn default() -> Self {
        State {
            bar_s: [DEFAULT_BAR_S; 5],
            learned: [0; 5],
            level: None,
            in_bar_s: 0.0,
            clean: false,
            last_poll: 0,
            online: false,
            pending: None,
            off_since: 0,
            off_spare: None,
            off_spare_full: false,
            spare: None,
            spare_full_since: 0,
        }
    }
}

fn file_path() -> PathBuf {
    crate::data_file("arctis-battery.txt")
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

impl State {
    pub fn load() -> State {
        let mut s = State::default();
        let text = std::fs::read_to_string(file_path()).unwrap_or_default();
        let mut pend: (Option<u8>, u64, f64, bool) = (None, 0, 0.0, false);
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            match k {
                "level" => s.level = v.parse().ok(),
                "in_bar_s" => s.in_bar_s = v.parse().unwrap_or(0.0),
                "clean" => s.clean = v == "true",
                "last_poll" => s.last_poll = v.parse().unwrap_or(0),
                "online" => s.online = v == "true",
                "pending" => pend.0 = v.parse().ok(),
                "pending_since" => pend.1 = v.parse().unwrap_or(0),
                "pending_in_bar_s" => pend.2 = v.parse().unwrap_or(0.0),
                "pending_clean" => pend.3 = v == "true",
                "off_since" => s.off_since = v.parse().unwrap_or(0),
                "off_spare" => s.off_spare = v.parse().ok(),
                "off_spare_full" => s.off_spare_full = v == "true",
                "spare" => s.spare = v.parse().ok(),
                "spare_full_since" => s.spare_full_since = v.parse().unwrap_or(0),
                _ => {
                    // bar1_s .. bar4_s, bar1_learned .. bar4_learned
                    let n = k.as_bytes().get(3).and_then(|c| (*c as char).to_digit(10)).unwrap_or(0) as usize;
                    if (1..=4).contains(&n) && k.starts_with("bar") {
                        if k.ends_with("_s") {
                            if let Ok(x) = v.parse::<f64>() {
                                if x > 60.0 {
                                    s.bar_s[n] = x;
                                }
                            }
                        } else if k.ends_with("_learned") {
                            s.learned[n] = v.parse().unwrap_or(0);
                        }
                    }
                }
            }
        }
        s.pending = pend.0.map(|b| (b, pend.1, pend.2, pend.3));
        s
    }

    pub fn save(&self) {
        let mut text = String::from("# Learned battery timing (headset-on seconds per bar). Delete this file to start over.\n");
        for n in 1..=4 {
            text += &format!("bar{n}_s = {:.0}\nbar{n}_learned = {}\n", self.bar_s[n], self.learned[n]);
        }
        let opt = |v: Option<u8>| v.map_or("none".to_string(), |l| l.to_string());
        text += &format!(
            "level = {}\nin_bar_s = {:.0}\nclean = {}\nlast_poll = {}\nonline = {}\n",
            opt(self.level),
            self.in_bar_s,
            self.clean,
            self.last_poll,
            self.online
        );
        let (pb, ps, pi, pc) = self.pending.map_or((None, 0, 0.0, false), |(b, s, i, c)| (Some(b), s, i, c));
        text += &format!("pending = {}\npending_since = {ps}\npending_in_bar_s = {pi:.0}\npending_clean = {pc}\n", opt(pb));
        text += &format!(
            "off_since = {}\noff_spare = {}\noff_spare_full = {}\nspare = {}\nspare_full_since = {}\n",
            self.off_since,
            opt(self.off_spare),
            self.off_spare_full,
            opt(self.spare),
            self.spare_full_since
        );
        let _ = std::fs::write(file_path(), text);
    }

    /// True when the spare has shown 4 bars in the charger long enough to be really full.
    fn spare_is_full(&self, now: u64) -> bool {
        self.spare == Some(4) && self.spare_full_since != 0 && now.saturating_sub(self.spare_full_since) >= FULL_AFTER_S
    }

    /// Feeds one poll: `level` = headset bars (0..4) when it is on, None when it is off;
    /// `spare` = bars of the spare battery in the base station.
    pub fn update(&mut self, level: Option<u8>, spare: Option<u8>, now: u64) {
        let gap = now.saturating_sub(self.last_poll);
        let was_online = self.online;
        let counted = gap <= MAX_GAP_S && was_online && self.level.is_some() && level.is_some();
        // The spare as it was before this poll (a swap changes it).
        let spare_was_full = self.spare_is_full(self.last_poll);
        let spare_before = self.spare;
        self.last_poll = now;
        self.online = level.is_some();
        // Keep track of how long the spare has shown 4 bars.
        if spare == Some(4) {
            if self.spare != Some(4) || self.spare_full_since == 0 {
                self.spare_full_since = now;
            }
        } else {
            self.spare_full_since = 0;
        }
        self.spare = spare;

        let Some(new) = level else {
            // Headset off: keep the bar and its time; the off time is not counted.
            if was_online {
                self.off_since = now;
                self.off_spare = spare_before;
                self.off_spare_full = spare_was_full;
                self.pending = None;
            }
            return;
        };
        let Some(old) = self.level else {
            // First reading: we did not see this bar begin.
            self.level = Some(new);
            self.in_bar_s = 0.0;
            self.clean = false;
            self.off_since = 0;
            return;
        };

        if !was_online {
            // Back on after the headset was off. Was the battery swapped?
            let off_for = if self.off_since == 0 { u64::MAX } else { now.saturating_sub(self.off_since) };
            self.off_since = 0;
            // A swap puts the spare into the headset and the old battery into the charger.
            let seen_swap = off_for < SWAP_MAX_S && Some(new) == self.off_spare && spare != self.off_spare;
            if new > old || seen_swap {
                self.level = Some(new);
                self.in_bar_s = 0.0;
                // A truly full battery starts bar 4 now, so it can teach us.
                self.clean = new == 4 && self.off_spare_full;
            } else if new != old {
                // Fewer bars after an off time: a reading we cannot time.
                self.level = Some(new);
                self.in_bar_s = 0.0;
                self.clean = false;
            } else if off_for < SWAP_MAX_S {
                // Same bars after a short off: maybe a swap we cannot see. Keep the guess, but don't learn.
                self.clean = false;
            }
            return;
        }

        // Headset on before and now: count the time in the current bar.
        if counted {
            self.in_bar_s += gap as f64;
        } else if gap > MAX_GAP_S {
            // Missed time (nothing running, PC asleep): the guess keeps going, but this bar can't teach us.
            self.clean = false;
            if let Some(p) = &mut self.pending {
                p.3 = false;
            }
        }

        if new == old {
            // A flicker went back: forget it (the bar goes on).
            self.pending = None;
            return;
        }
        match self.pending {
            Some((b, since, at, no_gap)) if b == new => {
                if now.saturating_sub(since) < SETTLE_S {
                    return;
                }
                // The new bar count held: accept it. It began when we first saw it.
                if new + 1 == old && self.clean && (1..=4).contains(&old) {
                    let measured = at;
                    let o = old as usize;
                    if (MIN_BAR_S..=MAX_BAR_S).contains(&measured) {
                        self.bar_s[o] =
                            if self.learned[o] == 0 { measured } else { self.bar_s[o] * (1.0 - LEARN_RATE) + measured * LEARN_RATE };
                        self.learned[o] += 1;
                    }
                }
                self.clean = new + 1 == old && no_gap;
                self.level = Some(new);
                self.in_bar_s = (self.in_bar_s - at).max(0.0);
                self.pending = None;
            }
            _ => {
                // A new bar count: wait to see if it holds.
                self.pending = Some((new, now, self.in_bar_s, true));
            }
        }
    }

    /// Best guess in percent, or None when the headset is off.
    pub fn percent(&self, online: bool) -> Option<u8> {
        if !online {
            return None;
        }
        let l = self.level?;
        if l == 0 {
            return Some(0);
        }
        let lo = (l as f64 - 1.0) * 25.0;
        let left = (1.0 - self.in_bar_s / self.bar_s[l as usize]).clamp(0.0, 1.0);
        // Stay inside the bar the base station reports: never show 50 % while it says 1 bar.
        let p = (lo + 25.0 * left).round().clamp(lo + 1.0, lo + 25.0);
        Some(p as u8)
    }

    /// True once at least one bar has been measured.
    pub fn trained(&self) -> bool {
        self.learned.iter().any(|&n| n > 0)
    }
}

/// Asks the base station for the headset state and both batteries (read-only commands,
/// as in HeadsetControl): 41 AA -> 4 online / 2 offline, 40 AA -> headset 0..4 bars,
/// 42 AA -> spare battery in the base station 0..4 bars. None when the base station is unplugged.
fn read_base() -> Option<(bool, Option<u8>, Option<u8>)> {
    let dev = crate::hid::open_base().ok()?;
    // Lock per question, not for all three, so the screen's Clawd never waits long (this runs every second).
    let ask = |cmd| {
        let v = {
            let _io = crate::hid::lock();
            dev.query(cmd)
        };
        std::thread::sleep(std::time::Duration::from_millis(40));
        v
    };
    let online = ask(0x41) == Some(0x04);
    let headset = if online { ask(0x40).filter(|&b| b <= 4) } else { None };
    let spare = ask(0x42).filter(|&b| b <= 4);
    Some((online, headset, spare))
}

/// What one poll found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    /// False when the base station is unplugged (then nothing else is known).
    pub base_found: bool,
    /// The headset is on.
    pub online: bool,
    /// Headset bars (0..4) as the base station shows them.
    pub bars: Option<u8>,
    /// The learned estimate in percent (None when the headset is off).
    pub pct: Option<u8>,
    /// True until at least one bar has been timed: the percent is a rough guess (shown with ~).
    pub learning: bool,
    /// Bars of the spare battery in the base station.
    pub spare: Option<u8>,
}

impl Reading {
    pub const NO_BASE: Reading = Reading { base_found: false, online: false, bars: None, pct: None, learning: false, spare: None };

    /// JSON for the page's setBattery(): {"online","bars","pct","learning","spare"}, or null when the
    /// base station is unplugged.
    pub fn to_json(self) -> String {
        if !self.base_found {
            return "null".into();
        }
        let opt = |v: Option<u8>| v.map_or("null".to_string(), |b| b.to_string());
        format!(
            r#"{{"online":{},"bars":{},"pct":{},"learning":{},"spare":{}}}"#,
            self.online,
            opt(self.bars),
            opt(self.pct),
            self.learning,
            opt(self.spare)
        )
    }
}

/// One poll: reads the base station and updates the learned state.
pub fn poll() -> Reading {
    let Some((online, bars, spare)) = read_base() else { return Reading::NO_BASE };
    let mut s = State::load();
    s.update(if online { bars } else { None }, spare, now());
    s.save();
    Reading { base_found: true, online, bars, pct: s.percent(online), learning: !s.trained(), spare }
}

/// `--track`: no window; polls every 20 s so the battery is timed even when the window is closed.
/// Uses ~1 MB of memory and almost no CPU.
pub fn track_forever() -> ! {
    loop {
        poll();
        std::thread::sleep(std::time::Duration::from_secs(20));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(s: &mut State, t: &mut u64, level: Option<u8>, spare: Option<u8>, secs: u64) {
        let end = *t + secs;
        while *t < end {
            *t += 20;
            s.update(level, spare, *t);
        }
    }

    /// Old battery at 1 bar, spare full in the charger for 2 h, then a quick swap.
    fn swapped_in_full(t: &mut u64) -> State {
        let mut s = State::default();
        run(&mut s, t, Some(1), Some(4), 7200);
        run(&mut s, t, None, None, 40); // battery out, spare out of the charger
        run(&mut s, t, Some(4), Some(1), 60); // full one in the headset, old one charging
        s
    }

    #[test]
    fn learns_bar_length_and_estimates() {
        let mut t = 1_000_000;
        let mut s = swapped_in_full(&mut t);
        assert!(s.clean, "fresh battery bar should be clean");
        run(&mut s, &mut t, Some(4), Some(1), 7140);
        run(&mut s, &mut t, Some(3), Some(1), 80);
        assert_eq!(s.learned[4], 1);
        assert!((s.bar_s[4] - 7220.0).abs() < 60.0, "learned {}", s.bar_s[4]);
        assert!(s.clean, "the next bar starts clean");
        // Halfway through bar 3 with the default 2.5 h length: ~62 %.
        run(&mut s, &mut t, Some(3), Some(1), 4420);
        let p = s.percent(true).unwrap();
        assert!((60..=64).contains(&p), "got {p}");
    }

    #[test]
    fn flicker_is_ignored() {
        let mut t = 1_000_000;
        let mut s = swapped_in_full(&mut t);
        run(&mut s, &mut t, Some(4), Some(1), 1800);
        // 3 bars for 40 s, then 4 again: not a real drop.
        run(&mut s, &mut t, Some(3), Some(1), 40);
        run(&mut s, &mut t, Some(4), Some(1), 3600);
        assert_eq!(s.level, Some(4));
        assert_eq!(s.learned[4], 0);
        // The real drop: the whole time counts.
        run(&mut s, &mut t, Some(3), Some(1), 100);
        assert_eq!(s.learned[4], 1);
        assert!((s.bar_s[4] - 5500.0).abs() < 100.0, "learned {}", s.bar_s[4]);
    }

    #[test]
    fn too_short_bar_is_not_learned() {
        let mut t = 1_000_000;
        let mut s = swapped_in_full(&mut t);
        run(&mut s, &mut t, Some(4), Some(1), 600);
        run(&mut s, &mut t, Some(3), Some(1), 100);
        assert_eq!(s.level, Some(3));
        assert_eq!(s.learned[4], 0);
    }

    #[test]
    fn spare_not_full_long_enough_does_not_teach() {
        let mut t = 1_000_000;
        let mut s = State::default();
        run(&mut s, &mut t, Some(1), Some(3), 3600);
        run(&mut s, &mut t, Some(1), Some(4), 600); // only 10 min at 4 bars: maybe 80 %
        run(&mut s, &mut t, None, None, 40);
        run(&mut s, &mut t, Some(4), Some(1), 60);
        assert_eq!(s.level, Some(4));
        assert!(!s.clean);
    }

    #[test]
    fn swap_with_same_bars_is_not_learned() {
        let mut t = 1_000_000;
        let mut s = swapped_in_full(&mut t);
        run(&mut s, &mut t, Some(4), Some(4), 3600); // old one charged back to 4 bars
        run(&mut s, &mut t, None, None, 40);
        run(&mut s, &mut t, Some(4), Some(4), 60); // 4 bars to 4 bars: we can't see it
        assert!(!s.clean);
        run(&mut s, &mut t, Some(4), Some(4), 3600);
        run(&mut s, &mut t, Some(3), Some(4), 100);
        assert_eq!(s.learned[4], 0);
    }

    #[test]
    fn long_off_keeps_the_bar_clean() {
        let mut t = 1_000_000;
        let mut s = swapped_in_full(&mut t);
        run(&mut s, &mut t, Some(4), Some(1), 3600);
        run(&mut s, &mut t, None, Some(2), 8 * 3600); // off for the night
        run(&mut s, &mut t, Some(4), Some(4), 3600);
        assert!(s.clean);
        run(&mut s, &mut t, Some(3), Some(4), 100);
        assert_eq!(s.learned[4], 1);
    }

    #[test]
    fn gaps_and_off_time_are_not_counted() {
        let mut s = State::default();
        let mut t = 2_000_000;
        run(&mut s, &mut t, Some(2), Some(4), 600);
        let before = s.in_bar_s;
        run(&mut s, &mut t, None, Some(4), 3600);
        run(&mut s, &mut t, Some(2), Some(4), 20);
        assert!((s.in_bar_s - before).abs() < 1.0);
        // App closed for an hour (no polls), then back.
        t += 3600;
        s.update(Some(2), Some(4), t);
        assert!((s.in_bar_s - before).abs() < 1.0);
        assert!(!s.clean);
    }

    #[test]
    fn reading_json_is_what_the_page_reads() {
        assert_eq!(Reading::NO_BASE.to_json(), "null");
        let r = Reading { base_found: true, online: true, bars: Some(3), pct: Some(66), learning: true, spare: None };
        assert_eq!(r.to_json(), r#"{"online":true,"bars":3,"pct":66,"learning":true,"spare":null}"#);
    }

    #[test]
    fn estimate_stays_inside_reported_bar() {
        let mut s = State::default();
        s.level = Some(2);
        s.in_bar_s = 1e9;
        assert_eq!(s.percent(true), Some(26));
        s.in_bar_s = 0.0;
        assert_eq!(s.percent(true), Some(50));
        assert_eq!(s.percent(false), None);
    }
}
