//! The base station screen (128 x 48, one bit per pixel): a still pixel Clawd plus the battery.
//! The moving Clawd lives in the app window only (see `run`); the screen gets one picture every 5 s (see `show`).
//!
//! Screen protocol (from loteran/Arctis-Sound-Manager, verified on this base station, tools/oled-test.ps1):
//!   Output report  D0 01 0F = take the screen   D1 00 10 = set write offset   D0 00 00 = give it back
//!   Feature report (1025 bytes): [00] D2 00 <768 bytes>; byte (y/8)*128 + x, bit y%8 (bit 0 = top).
//! The base station takes its screen back by itself (0F = 15 s), so we take it again every 5 s.
//! Keep it this slow: up to 12 pictures a second made the screen scroll, jump and flash (2026-12-15), until the
//! base station was restarted. The steps and waits are the ones of tools/oled-test.ps1.
//!
//! Burn-in (tools/burnin-test.ps1, photo 2026-12-12): the old home screen burned "PC" into the top middle
//! and the speaker / volume bar into the whole bottom band. Lit pixels show burn-in; dark ones do not.
//! So the design keeps those zones dark (see `assert_safe`), and shifts everything by 1 px every 2 minutes.

use crate::battery::Reading;
use crate::hid;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const W: usize = 128;
const H: usize = 48;
const FPS: u64 = 12;

/// Where Clawd walks (screen x of his sprite column 0): the right half, next to the panel, so the two look
/// centered together. At his closest, only his left arm touches the "PC" burn (the user's choice).
const WALK_MIN: i32 = 72; // his left arm only just touches the "PC" burn (seen up to x 77)
const WALK_MAX: i32 = 102; // widest frame (25 px, the wave) plus the anti-burn shift ends at x 127
/// Where he starts: the middle of his walk.
const WALK_HOME: i32 = (WALK_MIN + WALK_MAX) / 2;

/// Burned-in zones (x0, y0, x1, y1, inclusive): never light these. The bottom band starts 2 rows into the burn,
/// so Clawd can stand low enough to look right (his feet touch the burn's top edge).
/// The "PC" burn (seen at x 54-77, y 7-21) is not in the list: Clawd may walk over it.
const BURNED: [(i32, i32, i32, i32); 1] = [
    (0, 30, 127, 47), // speaker, volume waves, volume bar (seen from y 28)
];

/// Screen commands (Output reports), see the top of this file.
const TAKE_SCREEN: [u8; 3] = [0xD0, 0x01, 0x0F];
const SET_OFFSET: [u8; 3] = [0xD1, 0x00, 0x10];
const GIVE_BACK: [u8; 3] = [0xD0, 0x00, 0x00];
/// How often the picture is sent, and the waits after TAKE_SCREEN and after SET_OFFSET.
const SEND_EVERY: Duration = Duration::from_secs(5);
const TAKE_GAP: Duration = Duration::from_millis(250);
const OFFSET_GAP: Duration = Duration::from_millis(50);

// ---------- shared state ----------

/// The latest battery reading (for the panel and for sleeping when the headset is off).
static INFO: Mutex<Reading> = Mutex::new(Reading::NO_BASE);
static ENABLED: AtomicBool = AtomicBool::new(true);
/// Clawd sleeps (no sound, or the headset is off): his eyes are shut on the screen too.
static ASLEEP: AtomicBool = AtomicBool::new(false);
static RUNNING: AtomicBool = AtomicBool::new(false);
/// Receives each frame's pose (JSON).
type PoseSink = Box<dyn Fn(String) + Send>;
/// The app window copies this Clawd: each frame's pose goes to SINK while the window is open.
static SINK: Mutex<Option<PoseSink>> = Mutex::new(None);
static VIEW_OPEN: AtomicBool = AtomicBool::new(false);
/// Actions the app asked for (a click on Clawd, a setting change), in order.
static REQUEST: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Where each frame's pose goes (as JSON), for the app window's Clawd to copy.
pub fn set_sink(f: impl Fn(String) + Send + 'static) {
    *SINK.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(f));
}

/// The app window is open (poses go to the sink only then).
pub fn set_view_open(on: bool) {
    VIEW_OPEN.store(on, Ordering::Relaxed);
}

/// "hop,wave" from the app: play these in order (ignored while he sleeps).
pub fn request(names: &str) {
    let mut r = REQUEST.lock().unwrap_or_else(|e| e.into_inner());
    *r = names.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
}

pub fn set_battery(reading: Reading) {
    *INFO.lock().unwrap_or_else(|e| e.into_inner()) = reading;
}

/// The tray menu's "Clawd on base station screen" switch, saved as "on" / "off".
fn switch_file() -> std::path::PathBuf {
    crate::data_file("arctis-oled.txt")
}

pub fn enabled() -> bool {
    std::fs::read_to_string(switch_file()).map_or(true, |s| s.trim() != "off")
}

pub fn set_enabled(on: bool) {
    let _ = std::fs::write(switch_file(), if on { "on" } else { "off" });
    ENABLED.store(on, Ordering::Relaxed);
}

/// Starts the screen thread (once).
pub fn start() {
    ENABLED.store(enabled(), Ordering::Relaxed);
    if RUNNING.swap(true, Ordering::Relaxed) {
        return;
    }
    std::thread::spawn(run);
    std::thread::spawn(show);
}

/// Gives the screen back to the base station (on Quit).
pub fn stop() {
    ENABLED.store(false, Ordering::Relaxed);
    std::thread::sleep(Duration::from_millis(250)); // let the thread see it and release
    let _io = hid::lock();
    if let Ok(dev) = hid::open_base() {
        let _ = dev.command(&GIVE_BACK);
    }
}

// ---------- drawing ----------

struct Canvas {
    px: [[bool; W]; H],
    ox: i32,
    oy: i32,
}

impl Canvas {
    fn new(ox: i32, oy: i32) -> Canvas {
        Canvas { px: [[false; W]; H], ox, oy }
    }
    fn set(&mut self, x: i32, y: i32, on: bool) {
        let (x, y) = (x + self.ox, y + self.oy);
        if (0..W as i32).contains(&x) && (0..H as i32).contains(&y) {
            self.px[y as usize][x as usize] = on;
        }
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, on: bool) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.set(xx, yy, on);
            }
        }
    }
    fn text(&mut self, x: i32, y: i32, s: &str) -> i32 {
        let mut cx = x;
        for ch in s.chars() {
            let g = glyph(ch);
            for (r, row) in g.iter().enumerate() {
                for c in 0..5 {
                    if row & (0x10 >> c) != 0 {
                        self.set(cx + c, y + r as i32, true);
                    }
                }
            }
            cx += if ch == ' ' { 4 } else { 6 };
        }
        cx - x
    }
    /// Keeps burned-in zones dark, whatever was drawn.
    fn assert_safe(&mut self) {
        for (x0, y0, x1, y1) in BURNED {
            for y in y0..=y1 {
                for x in x0..=x1 {
                    self.px[y as usize][x as usize] = false;
                }
            }
        }
    }
    fn report(&self) -> Vec<u8> {
        let mut b = vec![0u8; 1025];
        b[1] = 0xD2;
        for y in 0..H {
            for x in 0..W {
                if self.px[y][x] {
                    b[3 + (y / 8) * W + x] |= 1 << (y % 8);
                }
            }
        }
        b
    }
}

/// 5 x 7 font. Each row: 5 bits, the left pixel is 0x10.
#[rustfmt::skip]
fn glyph(c: char) -> [u8; 7] {
    match c.to_ascii_uppercase() {
        'A' => [14, 17, 17, 31, 17, 17, 17], 'B' => [30, 17, 17, 30, 17, 17, 30], 'C' => [14, 17, 16, 16, 16, 17, 14],
        'D' => [30, 17, 17, 17, 17, 17, 30], 'E' => [31, 16, 16, 30, 16, 16, 31], 'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [14, 17, 16, 23, 17, 17, 15], 'H' => [17, 17, 17, 31, 17, 17, 17], 'I' => [14, 4, 4, 4, 4, 4, 14],
        'J' => [7, 2, 2, 2, 2, 18, 12], 'K' => [17, 18, 20, 24, 20, 18, 17], 'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17], 'N' => [17, 17, 25, 21, 19, 17, 17], 'O' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16], 'Q' => [14, 17, 17, 17, 21, 18, 13], 'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30], 'T' => [31, 4, 4, 4, 4, 4, 4], 'U' => [17, 17, 17, 17, 17, 17, 14],
        'V' => [17, 17, 17, 17, 17, 10, 4], 'W' => [17, 17, 17, 21, 21, 21, 10], 'X' => [17, 17, 10, 4, 10, 17, 17],
        'Y' => [17, 17, 10, 4, 4, 4, 4], 'Z' => [31, 1, 2, 4, 8, 16, 31],
        '0' => [14, 17, 19, 21, 25, 17, 14], '1' => [4, 12, 4, 4, 4, 4, 14], '2' => [14, 17, 1, 2, 4, 8, 31],
        '3' => [31, 2, 4, 2, 1, 17, 14], '4' => [2, 6, 10, 18, 31, 2, 2], '5' => [31, 16, 30, 1, 1, 17, 14],
        '6' => [6, 8, 16, 30, 17, 17, 14], '7' => [31, 1, 2, 4, 8, 8, 8], '8' => [14, 17, 17, 14, 17, 17, 14],
        '9' => [14, 17, 17, 15, 1, 2, 12],
        '%' => [24, 25, 2, 4, 8, 19, 3], '~' => [0, 0, 8, 21, 2, 0, 0], '-' => [0, 0, 0, 31, 0, 0, 0],
        '.' => [0, 0, 0, 0, 0, 12, 12], ':' => [0, 12, 12, 0, 12, 12, 0],
        _ => [0; 7],
    }
}

// ---------- Clawd ----------
// Sprites on claude.dev's half-cell grid (1 px each here): 25 x 21, body top = row 5, body = columns 4-19.
// The 6 wave frames are claude.dev's clawd-waving, pixel for pixel (O = lit).
// The same frames are in ui.html (WAVE_SPRITES): keep both copies the same.

#[rustfmt::skip]
const WAVE: [&str; 6] = [
    "XXXXXXXXXXXXXXXXXXXXXXXXX|XXXXXXXXXXXXXXXXXXXXXXXXX|XXXXXXXXXXXXXXXXXXXXXXXXX|XXXXXXXXXXXXXXXXXXXXXXXXX|XXXXXXXXXXXXXXXXXXXXXXXXX|XXXXXXXXXXXXXXXXXXXXXXXXX|XXXXXXXXXXXXXXXXXXXXXXXXX|XXXXOOOOOOOOOOOOOOOOXXXXX|XXXXOOOOOOOOOOOOOOOOXXXXX|XXXXOOOOOOOOOOOOOOOOXXXXX|XXXXOOOOOOOOOOOOOOOOXXXXX|XXXXOOOOOOOOOOOOOOOOXXXXX|XXXXOOXXOOOOOOOOXXOOXXXXX|OOOOOOXXOOOOOOOOXXOOOOOOX|OOOOOOOOOOOOOOOOOOOOOOOOX|OOOOOOOOOOOOOOOOOOOOOOOOX|OOOOOOOOOOOOOOOOOOOOOOOOX|XXXXOOOOOOOOOOOOOOOOXXXXX|XXXXOOOOOOOOOOOOOOOOXXXXX|XXXXOOXXOOXXXXOOXXOOXXXXX|XXXXOOXXOOXXXXOOXXOOXXXXX",
    "XXXXXXXXXXXXXXXXXXOOOOXXX|XXXXXXXXXXXXXXXXXXOOOOOXX|XXXXXXXXXXXXXXXXXXOOOOOXX|XXXXXXXXXXXXOOOOOOOOOOOXX|XXXXXXOOOOOOOOOOOOOOOOOOX|XXXXOOOOOOOOOOOOXXOOOOOOX|XXXXOOXXOOOOOOOOXXOOOOOOX|XXXXOOXXOOOOOOOOOOOOOOOOX|XXXXOOOOOOOOOOOOOOOOXXXXX|XXXXOOOOOOOOOOOOOOOOXXXXX|OOOOOOOOOOOOOOOOOOOOXXXXX|OOOOOOOOOOOOOOOOOOOOXXXXX|OOOOOOOOOOOOOOOOOOOOXXXXX|OOOOOOOOOOOOOOOOOOOOXXXXX|XXXXOOOOOOOOOOOOOOOOXXXXX|XXXXOOOOOOOOOOOOXXOOXXXXX|XXXXOOXXOOOOXXOOXXOOXXXXX|XXXXOOXXOOXXXXOOXXOOXXXXX|XXXXOOXXOOXXXXOOXXOOXXXXX|XXXXOOXXOOXXXXOOXXOOXXXXX|XXXXOOXXOOXXXXOOXXOOXXXXX",
    "XXXXXXXXXXXXXXXXXXXXXXXXX|XXXXXXXXXXXXXXXXOOOOXXXXX|XXXXXXXXXXXXXXXXOOOOXXXXX|XXXXXXXXXXXXXXXXOOOOXXXXX|XXXXXXXXXXXXOOOOOOOOXXXXX|XXXXOOOOOOOOOOOOOOOOXXXXX|XXXXOOOOOOOOOOOXXOOOXXXXX|XXXXOOOXXOOOOOXOOXOOXXXXX|XXXXOOXOOXOOOOOOOOOOXXXXX|OOOOOOOOOOOOOOOOOOOOXXXXX|OOOOOOOOOOOOOOOOOOOOXXXXX|OOOOOOOOOOOOOOOOOOOOXXXXX|OOOOOOOOOOOOOOOOOOOOXXXXX|XXXXOOOOOOOOOOOOOOOOXXXXX|XXXXOOOOOOOOOOOOOOOOXXXXX|XXXXOOOOOOOOOOOOOOOOXXXXX|XXXXOOOOOOOOOOOOOOOOXXXXX|XXXXOOXXOOXXXXOOXXOOXXXXX|XXXXOOXXOOXXXXOOXXOOXXXXX|XXXXOOXXOOXXXXOOXXOOXXXXX|XXXXOOXXOOXXXXOOXXOOXXXXX",
    "XXXXXXXXXXXXXXXXXXXXXXXXX|XXXXXXXXXXXXXXXOOOOXXXXXX|XXXXXXXXXXXXXXXOOOOXXXXXX|XXXXXXXXXXXXXXXOOOOXXXXXX|XXXXXXXXXXXXOOOOOOOOXXXXX|XXXXOOOOOOOOOOOOOOOOXXXXX|XXXXOOOOOOOOOOOXXOOOXXXXX|XXXXOOOXXOOOOOXOOXOOXXXXX|XXXXOOXOOXOOOOOOOOOOXXXXX|XXXXOOOOOOOOOOOOOOOOXXXXX|OOOOOOOOOOOOOOOOOOOOXXXXX|OOOOOOOOOOOOOOOOOOOOXXXXX|OOOOOOOOOOOOOOOOOOOOXXXXX|OOOOOOOOOOOOOOOOOOOOXXXXX|XXXXOOOOOOOOOOOOOOOOXXXXX|XXXXOOOOOOOOOOOOOOOOXXXXX|XXXXOOOOOOOOOOOOOOOOXXXXX|XXXXOOXXOOXXXXOOXXOOXXXXX|XXXXOOXXOOXXXXOOXXOOXXXXX|XXXXOOXXOOXXXXOOXXOOXXXXX|XXXXOOXXOOXXXXOOXXOOXXXXX",
    "XXXXXXXXXXXXXXXXXXXXXXXXX|XXXXXXXXXXXXXXXXOOOOXXXXX|XXXXXXXXXXXXXXXXOOOOXXXXX|XXXXXXXXXXXXXXXXOOOOXXXXX|XXXXXXXXXXXXOOOOOOOOXXXXX|XXXXOOOOOOOOOOOOOOOOXXXXX|XXXXOOOOOOOOOOOXXOOOXXXXX|XXXXOOOXXOOOOOXOOXOOXXXXX|XXXXOOXOOXOOOOOOOOOOXXXXX|XXXXOOOOOOOOOOOOOOOOXXXXX|OOOOOOOOOOOOOOOOOOOOXXXXX|OOOOOOOOOOOOOOOOOOOOXXXXX|OOOOOOOOOOOOOOOOOOOOXXXXX|OOOOOOOOOOOOOOOOOOOOXXXXX|XXXXOOOOOOOOOOOOOOOOXXXXX|XXXXOOOOOOOOOOOOOOOOXXXXX|XXXXOOOOOOOOOOOOOOOOXXXXX|XXXXOOXXOOXXXXOOXXOOXXXXX|XXXXOOXXOOXXXXOOXXOOXXXXX|XXXXOOXXOOXXXXOOXXOOXXXXX|XXXXOOXXOOXXXXOOXXOOXXXXX",
    "XXXXXXXXXXXXXXXXXXXXXXXXX|XXXXXXXXXXXXXXXXXXOOOOXXX|XXXXXXXXXXXXXXXXXXOOOOOXX|XXXXXXXXXXXXXXXXXXOOOOOXX|XXXXXXXXXXXXOOOOOOOOOOOXX|XXXXOOOOOOOOOOOOOOOOOOOOX|XXXXOOOOOOOOOOOXXOOOOOOOX|XXXXOOOXXOOOOOXOOXOOOOOOX|XXXXOOXOOXOOOOOOOOOOOOOOX|XXXXOOOOOOOOOOOOOOOOXXXXX|XXXXOOOOOOOOOOOOOOOOXXXXX|OOOOOOOOOOOOOOOOOOOOXXXXX|OOOOOOOOOOOOOOOOOOOOXXXXX|OOOOOOOOOOOOOOOOOOOOXXXXX|OOOOOOOOOOOOOOOOOOOOXXXXX|XXXXOOOOOOOOOOOOOOOOXXXXX|XXXXOOOOOOOOOOOOOOOOXXXXX|XXXXOOXXOOXXXXOOXXOOXXXXX|XXXXOOXXOOXXXXOOXXOOXXXXX|XXXXOOXXOOXXXXOOXXOOXXXXX|XXXXOOXXOOXXXXOOXXOOXXXXX",
];
/// claude.dev's order: frame 1, 2, 3, then 4/5 flapping, then 6 (indexes into WAVE).
const WAVE_SEQ: [usize; 13] = [0, 1, 2, 3, 4, 3, 4, 3, 4, 3, 4, 3, 5];
/// Raised-hand rows (0-3) go 3 rows higher, so the hand shows above the headset (as in the app).
const LIFT: i32 = 3;

/// Where Clawd's sprite row 0 / column 0 land on the screen.
const CX: i32 = 10;
const CY: i32 = 9;
/// The highest row a note or "z" floats up to. The screen's frame hides the top rows a little.
const TOP: i32 = 4;

fn draw_headset(c: &mut Canvas, dx: i32, dy: i32) {
    // Band over the head, then down to the ear cups beside it (sprite coordinates). dx, dy: moved by.
    for x in 7..=16 {
        c.set(CX + dx + x, CY + 2 + dy, true);
    }
    for (x, y) in [(6, 3), (17, 3), (5, 4), (18, 4)] {
        c.set(CX + dx + x, CY + y + dy, true);
    }
    c.rect(CX + dx + 2, CY + 5 + dy, 2, 3, true); // left cup
    c.rect(CX + dx + 20, CY + 5 + dy, 2, 3, true); // right cup
}

fn draw_sprite(c: &mut Canvas, s: &str, lift: bool) {
    let rows: Vec<&[u8]> = s.split('|').map(str::as_bytes).collect();
    let mut cells = Vec::new();
    for (r, row) in rows.iter().enumerate() {
        for (col, &ch) in row.iter().enumerate() {
            if ch == b'O' {
                let r = r as i32;
                cells.push((col as i32, if lift && r < 4 { r - LIFT } else { r }));
            }
        }
    }
    if lift {
        // Fill the longer arm with its own columns (where rows 2 and 3 are both lit).
        for (col, (&a, &b)) in rows[2].iter().zip(rows[3].iter()).enumerate() {
            if a == b'O' && b == b'O' {
                for k in 0..LIFT {
                    cells.push((col as i32, 1 + k)); // rows 1-3, between the lifted hand and row 4
                }
            }
        }
        // A dark 1 px gap around the raised arm, so it stands apart from the lit headset.
        for &(x, y) in &cells {
            if y < 5 {
                for (dx, dy) in [(-1, 0), (1, 0), (0, -1)] {
                    if !cells.contains(&(x + dx, y + dy)) {
                        c.set(CX + x + dx, CY + y + dy, false);
                    }
                }
            }
        }
    }
    for (x, y) in cells {
        c.set(CX + x, CY + y, true);
    }
}

// ---------- Clawd from parts, as in the app (ui.html) ----------
// Same parts, same poses, same 12 fps actions. One app half-cell (U) = 1 pixel here.
// Sprite coordinates (from CX, CY): body columns 4-19, rows 5-16; arms columns 0-3 and 20-23, rows 9-12;
// legs at columns 4, 8, 14, 18 (2 wide), rows 17-20; eyes 2 x 2 at columns 6 and 16, row 7.

#[derive(Clone, Copy, PartialEq, Default, Debug)]
enum Mood {
    #[default]
    Open,
    Happy,
    Shut,
}

/// One frame of an action (all moves in pixels; y < 0 is up). The same fields as in the app.
#[derive(Clone, Copy, Default)]
struct Pose {
    x: i32,
    y: i32,
    crouch: i32,
    al: i32,
    ar: i32,
    legs: [i32; 4],
    eyes: Mood,
    look: Option<(i32, i32)>,
    sprite: Option<usize>,
    hs: i32,
    /// A music note pops out of an ear cup when this pose starts: 1 = right, -1 = left.
    note: i32,
}

fn hold(list: &mut Vec<Pose>, p: Pose, n: usize) {
    for i in 0..n {
        list.push(if i == 0 { p } else { Pose { note: 0, ..p } });
    }
}

/// The app's ACTIONS (ui.html), frame for frame: keep both copies the same.
fn action(name: &str) -> Vec<Pose> {
    let d = Pose::default();
    let happy = Pose { eyes: Mood::Happy, ..d };
    let mut l = Vec::new();
    match name {
        "wave" => {
            for k in WAVE_SEQ {
                hold(&mut l, Pose { sprite: Some(k), hs: if k == 0 { 2 } else { 0 }, ..d }, 1);
            }
        }
        "hop" => {
            // Top at -6 (the app uses -7), so the headset band (row CY + 2) stays on screen with every anti-burn shift.
            hold(&mut l, Pose { crouch: 1, ..d }, 2);
            hold(&mut l, Pose { y: -3, al: 1, ar: 1, ..d }, 1);
            hold(&mut l, Pose { y: -5, al: 2, ar: 2, legs: [1; 4], ..d }, 2);
            hold(&mut l, Pose { y: -6, al: 2, ar: 2, legs: [1; 4], ..d }, 2);
            hold(&mut l, Pose { y: -4, al: 1, ar: 1, ..d }, 1);
            hold(&mut l, Pose { crouch: 1, ..d }, 2);
        }
        "dance" => {
            for i in 0..8 {
                let s = if i % 2 == 1 { 1 } else { -1 };
                let legs = if s > 0 { [2, 0, 2, 0] } else { [0, 2, 0, 2] };
                hold(&mut l, Pose { x: s, al: if s > 0 { 3 } else { 0 }, ar: if s > 0 { 0 } else { 3 }, legs, ..happy }, 3);
                hold(&mut l, Pose { crouch: 1, al: 1, ar: 1, ..happy }, 2);
            }
        }
        "vibe" => {
            for i in 0..6 {
                hold(&mut l, Pose { crouch: 1, note: if i % 2 == 1 { -1 } else { 1 }, ..happy }, 3);
                hold(&mut l, Pose { y: -1, ar: if i % 2 == 1 { 2 } else { 0 }, ..happy }, 3);
            }
        }
        "look" => {
            for ((x, y), n) in
                [((1, 0), 3), ((1, -1), 3), ((0, -1), 3), ((-1, -1), 3), ((-1, 0), 4), ((-1, 1), 3), ((0, 1), 3), ((1, 0), 4), ((0, 0), 3)]
            {
                hold(&mut l, Pose { look: Some((x, y)), ..d }, n);
            }
        }
        "wiggle" => {
            for _ in 0..4 {
                hold(&mut l, Pose { x: -1, ..happy }, 1);
                hold(&mut l, Pose { x: 1, ..happy }, 1);
            }
        }
        _ => {
            // "nod": a quick "got it" when a setting changes.
            hold(&mut l, Pose { crouch: 1, ..happy }, 2);
            hold(&mut l, Pose { y: -1, ..happy }, 1);
            hold(&mut l, happy, 2);
        }
    }
    l
}

/// The app's idle mix (name, weight).
const IDLE_MIX: [(&str, u64); 6] = [("wave", 2), ("hop", 2), ("dance", 2), ("vibe", 2), ("look", 4), ("wiggle", 1)];

fn draw_clawd(c: &mut Canvas, p: &Pose, mood: Mood, look: (i32, i32)) {
    if let Some(k) = p.sprite {
        // The wave: claude.dev's sprite; only the headset moves (down 2 in the squat).
        draw_headset(c, 0, p.hs);
        draw_sprite(c, WAVE[k], true);
        return;
    }
    let (dx, dy) = (p.x, p.y + p.crouch + p.hs);
    // Legs: bent knees make them shorter, the feet stay on the floor; a lift moves the whole leg up.
    for (i, lx) in [4, 8, 14, 18].into_iter().enumerate() {
        let top = 17 + dy - p.legs[i];
        let bottom = 20 + p.y + p.hs - p.legs[i];
        if bottom >= top {
            c.rect(CX + lx + dx, CY + top, 2, bottom - top + 1, true);
        }
    }
    c.rect(CX + dx, CY + 9 + dy - p.al, 4, 4, true); // left arm
    c.rect(CX + 20 + dx, CY + 9 + dy - p.ar, 4, 4, true); // right arm
    c.rect(CX + 4 + dx, CY + 5 + dy, 16, 12, true); // body
    draw_headset(c, dx, dy);
    // Eyes are cut out of the body.
    let (lx, ly) = look;
    for ex in [6, 16] {
        let (x, y) = (CX + ex + dx + lx, CY + 7 + dy + ly);
        match mood {
            Mood::Open => c.rect(x, y, 2, 2, false),
            Mood::Shut => c.rect(x, y + 1, 2, 1, false),
            Mood::Happy => {
                c.rect(x, y, 2, 1, false);
                c.set(x - 1, y + 1, false);
                c.set(x + 2, y + 1, false);
            }
        }
    }
}

/// A note or a "z" that floats up and away, in 8 steps (as in the app).
struct Particle {
    z: bool,
    x: i32,
    y: i32,
    dx: i32,
    rise: i32,
    born: u64,
    life: u64,
}

fn draw_particle(c: &mut Canvas, q: &Particle, frame: u64) {
    let k = ((frame - q.born) as f64 / q.life as f64 * 8.0).round() / 8.0;
    let (x, y) = (q.x + (q.dx as f64 * k).round() as i32, q.y - (q.rise as f64 * k).round() as i32);
    let rows: &[u8] = if q.z { &[7, 1, 2, 4, 7] } else { &[3, 2, 2, 6, 6] }; // z / â™ª, 3 wide
    for (r, bits) in rows.iter().enumerate() {
        for k in 0..3 {
            if bits & (4 >> k) != 0 {
                c.set(x + k, y + r as i32, true);
            }
        }
    }
}

/// 3 x 5 small font, for "arctis.pro". Each row: 3 bits, left pixel = 4.
#[rustfmt::skip]
fn small(c: char) -> [u8; 5] {
    match c.to_ascii_lowercase() {
        'a' => [2, 5, 7, 5, 5], 'c' => [3, 4, 4, 4, 3], 'd' => [6, 5, 5, 5, 6], 'e' => [7, 4, 6, 4, 7],
        'i' => [7, 2, 2, 2, 7], 'l' => [4, 4, 4, 4, 7], 'r' => [6, 5, 6, 5, 5], 's' => [3, 4, 2, 1, 6],
        'w' => [5, 5, 7, 7, 5], 'o' => [2, 5, 5, 5, 2], 'p' => [6, 5, 6, 4, 4], 't' => [2, 7, 2, 2, 3],
        '.' => [0, 0, 0, 0, 2],
        _ => [0; 5],
    }
}

fn small_text(c: &mut Canvas, x: i32, y: i32, s: &str) {
    for (i, ch) in s.chars().enumerate() {
        for (r, row) in small(ch).iter().enumerate() {
            for k in 0..3 {
                if row & (4 >> k) != 0 {
                    c.set(x + i as i32 * 4 + k, y + r as i32, true);
                }
            }
        }
    }
}

/// Left side (Clawd walks on the right, as in the app): small "arctis.pro", then a tall battery with the
/// percent beside it. The panel is x 11-52, y 7-27 (y 6-26 when shifted up): left of the "PC" burn (seen from x 54), even with the
/// anti-burn shift, and above the bottom burn (seen from y 28).
fn draw_panel(c: &mut Canvas, info: &Reading) {
    const X: i32 = 11;
    // The battery's bottom (Y + 20) stays just above the bottom burn (seen from y 28). The frame hides the top rows a
    // little, and the anti-burn shift moves the panel 1 px up half the time, so the text starts at row 7 (6 when shifted).
    const Y: i32 = 7;
    small_text(c, X, Y, "arctis.pro");

    // Battery icon: 14 x 13 with a nub, fill = level. The percent goes beside it, in the middle.
    let (bx, by, bw, bh) = (X, Y + 8, 14, 13);
    c.rect(bx, by, bw, 1, true);
    c.rect(bx, by + bh - 1, bw, 1, true);
    c.rect(bx, by, 1, bh, true);
    c.rect(bx + bw - 1, by, 1, bh, true);
    c.rect(bx + bw, by + 4, 1, bh - 8, true); // nub
    let label = if !info.base_found {
        "--".to_string()
    } else if !info.online {
        "OFF".to_string()
    } else {
        match info.pct {
            Some(p) => {
                let fill = ((p.min(100) as f64 / 100.0) * (bw - 4) as f64).round() as i32;
                c.rect(bx + 2, by + 2, fill, bh - 4, true);
                format!("{}{}%", if info.learning { "~" } else { "" }, p)
            }
            None => "--".into(),
        }
    };
    c.text(bx + bw + 3, by + 3, &label);
}

/// `--oled-preview`: writes every frame of every action as text to arctis-oled-preview.txt
/// (# = lit, . = dark, : = burned zone, ! = lit in a burned zone), to check the design without
/// hardware. Drawn with the lowest anti-burn shift (1, 0). The first line counts burned pixels lit,
/// and pixels the top edge would cut off with the highest shift (oy = -1).
pub fn preview() {
    let info = Reading { base_found: true, online: true, bars: Some(2), pct: Some(46), learning: true, spare: None };
    let mut out = String::new();
    let mut bad = 0;
    let shots: Vec<(String, i32, Pose, Mood)> = {
        let mut v = Vec::new();
        for wx in [WALK_MIN, WALK_HOME, WALK_MAX] {
            v.push((format!("idle x{wx}"), wx, Pose::default(), Mood::Open));
            for name in ["wave", "hop", "dance", "vibe", "look", "wiggle", "nod"] {
                for (i, p) in action(name).into_iter().enumerate() {
                    v.push((format!("{name} {i} x{wx}"), wx, p, p.eyes));
                }
            }
            v.push((format!("sleep x{wx}"), wx, Pose { crouch: 1, ..Pose::default() }, Mood::Shut));
        }
        v
    };
    let mut cut = 0;
    for (name, wx, p, mood) in &shots {
        // Clawd, plus his note or "z" when it starts (frame 0) or ends (its last frame), shifted down by 1 (oy 0).
        let draw = |at_end: bool, oy: i32| {
            let mut c = Canvas::new(1, oy);
            let mut cl = Canvas::new(1 + wx - CX, oy);
            draw_clawd(&mut cl, p, *mood, p.look.unwrap_or((0, 0)));
            for y in 0..H {
                for x in 0..W {
                    c.px[y][x] |= cl.px[y][x];
                }
            }
            {
                if p.note != 0 || name.starts_with("sleep") {
                    let q = spawn(p.note == 0, p.note.max(0) > 0 || p.note == 0, *wx, 0, 4);
                    draw_particle(&mut c, &q, if at_end { q.life } else { 0 });
                }
            }
            c
        };
        // Top edge: drawn 9 rows below the highest shift (oy -1), so anything in rows 0-8 would be above row 0 with the anti-burn shift oy = -1.
        for at_end in [false, true] {
            cut += draw(at_end, 8).px[..9].iter().flatten().filter(|&&on| on).count();
        }
        let mut c = draw(false, 0);
        draw_panel(&mut c, &info);
        let before = c.px;
        c.assert_safe();
        let mut pic = String::new();
        let mut n = 0;
        for y in 0..H {
            for x in 0..W {
                let burned = BURNED.iter().any(|&(x0, y0, x1, y1)| (x0..=x1).contains(&(x as i32)) && (y0..=y1).contains(&(y as i32)));
                let ch = if before[y][x] && burned {
                    '!'
                } else if c.px[y][x] {
                    '#'
                } else if burned {
                    ':'
                } else {
                    '.'
                };
                n += (ch == '!') as i32;
                pic.push(ch);
            }
            pic.push('\n');
        }
        bad += n;
        if n > 0
            || name.ends_with(&format!(" x{WALK_HOME}"))
                && (name.starts_with("idle") || name.starts_with("hop 5") || name.starts_with("dance 0") || name.starts_with("sleep"))
        {
            out += &format!("--- {name} (lit in burned: {n}) ---\n{pic}");
        }
    }
    out = format!("frames: {}  lit in burned, all frames: {bad}  cut at the top: {cut}\n{out}", shots.len());
    let _ = std::fs::write(crate::data_file("arctis-oled-preview.txt"), out);
}

// ---------- animation loop ----------

/// The id of the selected preset tab (from the profiles file the page writes).
fn active_profile() -> String {
    let text = std::fs::read_to_string(crate::data_file("arctis-profiles.json")).unwrap_or_default();
    text.split("\"active\":\"").nth(1).and_then(|r| r.split('"').next()).unwrap_or("clawd").to_string()
}

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n.max(1)
    }
}

/// A note (from an ear cup) or a "z" (from the headset), kept inside Clawd's walk area (WALK_MIN to the right edge).
/// It rises to row TOP and no higher, so the top edge never cuts it.
fn spawn(z: bool, right: bool, wx: i32, born: u64, dx_extra: i32) -> Particle {
    let (mut x, dx, y, rise, life) = if z {
        if wx <= WALK_MAX - 3 {
            (wx + 21, 4, CY + 1, CY + 1 - TOP, 24)
        } else {
            (wx + 1, -4, CY + 1, CY + 1 - TOP, 24)
        }
    } else if right {
        (wx + 23, 3 + dx_extra % 3, CY + 3, CY + 3 - TOP, 17)
    } else {
        (wx + 1, -(3 + dx_extra % 3), CY + 3, CY + 3 - TOP, 17)
    };
    x = x.clamp(WALK_MIN - dx.min(0), W as i32 - 4 - dx.max(0));
    Particle { z, x, y, dx, rise, born, life }
}

/// The headset must stay off (or on) this long before Clawd leaves (or takes) the screen, so a dying battery
/// or one missed read does not make him come and go.
const HEADSET_SETTLE: Duration = Duration::from_secs(3);

/// The base station screen: one still picture every SEND_EVERY. Clawd stands somewhere else every 2 minutes, and
/// the whole picture moves by 1 px, so no pixel stays lit for long.
fn show() {
    const SPOTS: [i32; 4] = [WALK_HOME, WALK_MIN, WALK_HOME + 6, WALK_MAX];
    let start = Instant::now();
    let mut last_send: Option<Instant> = None;
    let mut owned = false;
    // Headset off: the base station shows its own screen, so Clawd leaves it until the headset is back.
    let mut headset_off = false;
    let mut settled = Instant::now();
    loop {
        std::thread::sleep(Duration::from_millis(200));
        let info = *INFO.lock().unwrap_or_else(|e| e.into_inner());
        if info.online != headset_off {
            settled = Instant::now();
        } else if settled.elapsed() >= HEADSET_SETTLE {
            headset_off = !info.online;
        }
        if !ENABLED.load(Ordering::Relaxed) || headset_off {
            if owned {
                let _io = hid::lock();
                if let Ok(d) = hid::open_base() {
                    let _ = d.command(&GIVE_BACK);
                }
                owned = false;
            }
            last_send = None;
            continue;
        }
        if last_send.is_some_and(|t| t.elapsed() < SEND_EVERY) {
            continue;
        }
        last_send = Some(Instant::now()); // also after a failed send: wait before the next try

        let step = (start.elapsed().as_secs() / 120) as usize;
        let (ox, oy) = [(0, 0), (1, 0), (1, -1), (0, -1)][step % 4];
        let mut c = Canvas::new(ox, oy);
        let mut cl = Canvas::new(ox + SPOTS[step % SPOTS.len()] - CX, oy);
        let mood = if ASLEEP.load(Ordering::Relaxed) { Mood::Shut } else { Mood::Open };
        draw_clawd(&mut cl, &Pose::default(), mood, (0, 0));
        for y in 0..H {
            for x in 0..W {
                c.px[y][x] |= cl.px[y][x];
            }
        }
        draw_panel(&mut c, &info);
        c.assert_safe();

        let _io = hid::lock();
        let Ok(d) = hid::open_base() else { continue };
        if d.command(&TAKE_SCREEN).is_err() {
            continue;
        }
        owned = true;
        std::thread::sleep(TAKE_GAP);
        if d.command(&SET_OFFSET).is_ok() {
            std::thread::sleep(OFFSET_GAP);
            let _ = d.feature(&c.report());
        }
    }
}

/// The moving Clawd: works out each frame's pose and sends it to the app window. Draws nothing on the base station.
fn run() {
    let start = Instant::now();
    let mut rng = Rng(start.elapsed().subsec_nanos() as u64 | 1);
    let mut frame: u64 = 0;
    // The current action (its frames and the frame it began), and when the next one starts.
    let mut act: Option<(Vec<Pose>, u64)> = Some((action("wave"), 7)); // hello!
    let mut next_at: u64 = u64::MAX;
    let mut blink = 0;
    let mut next_blink = 30;
    // Walking: where Clawd stands (screen x of sprite column 0) and where he goes.
    let mut wx: i32 = WALK_HOME;
    let mut target: i32 = WALK_HOME;
    let mut steps: u32 = 0;
    let mut profile = active_profile();
    let mut queue: Vec<String> = Vec::new();
    let mut last_request = Instant::now() - Duration::from_secs(60);
    let mut last_msg = String::new();
    // Sleep when the PC plays no sound for 10 seconds.
    let mut last_sound = Instant::now();
    let mut was_asleep = false;
    // While sound plays, notes pop out of the ear cups, left and right in turn.
    let mut next_note: u64 = 0;
    let mut note_right = true;

    loop {
        let tick = Instant::now();
        frame += 1;

        // Every 2 s: a new profile -> wave (unless the app already asked for its own move).
        if frame.is_multiple_of(FPS * 2) {
            let p = active_profile();
            if p != profile && last_request.elapsed() > Duration::from_secs(3) && !was_asleep {
                act = Some((action("wave"), frame));
                target = wx;
            }
            profile = p;
        }
        // Every half second: is an app playing sound? Windows system sounds (dings) don't count.
        if frame.is_multiple_of(6) {
            match crate::audio::sessions() {
                Some(apps) => {
                    if apps.iter().any(|&(pid, peak)| pid != 0 && peak > 0.0005) {
                        last_sound = Instant::now();
                    }
                }
                None => last_sound = Instant::now(), // can't tell: stay awake
            }
        }
        let info = *INFO.lock().unwrap_or_else(|e| e.into_inner());
        let asleep = !info.online || last_sound.elapsed() >= Duration::from_secs(10);
        if asleep && !was_asleep {
            act = None;
            queue.clear();
            target = wx;
        }
        if !asleep && was_asleep {
            act = Some((action("hop"), frame)); // wakes up with a hop, as in the app
        }
        was_asleep = asleep;
        ASLEEP.store(asleep, Ordering::Relaxed);
        // The app asked for moves (only sound wakes him, so not while asleep).
        let asked = std::mem::take(&mut *REQUEST.lock().unwrap_or_else(|e| e.into_inner()));
        if !asked.is_empty() {
            last_request = Instant::now();
            if !asleep {
                act = Some((action(&asked[0]), frame));
                queue = asked[1..].to_vec();
                target = wx;
            }
        }

        // --- what Clawd does this frame ---
        let mut p = Pose::default();
        let mut look = (0, 0);
        let mut note_now = 0;
        if asleep {
            p = Pose { crouch: ((frame / 12) % 2) as i32, ..p }; // slow breathing
        } else if let Some((list, f0)) = &act {
            // An action may be set to begin a few frames later (the hello wave); until then, stand still.
            if frame >= *f0 {
                let i = (frame - *f0) as usize;
                if i >= list.len() {
                    act = None;
                    if !queue.is_empty() {
                        act = Some((action(&queue.remove(0)), frame));
                    }
                    next_at = frame + 42 + rng.below(54); // 3.5-8 s, as in the app
                } else {
                    p = list[i];
                    if p.note != 0 {
                        note_now = p.note;
                    }
                }
            }
        } else if wx != target {
            // Walking: one pixel every other frame, legs in turn, eyes ahead.
            if frame.is_multiple_of(2) {
                wx += (target - wx).signum();
                steps += 1;
            }
            p.legs = if (steps / 2).is_multiple_of(2) { [1, 0, 1, 0] } else { [0, 1, 0, 1] };
            look = ((target - wx).signum(), 0);
            if wx == target {
                p.legs = [0; 4];
                next_at = frame + 42 + rng.below(54);
            }
        } else if frame >= next_at {
            if rng.below(3) == 0 {
                // Walk somewhere new in his free area.
                loop {
                    target = WALK_MIN + rng.below((WALK_MAX - WALK_MIN) as u64 + 1) as i32;
                    if (target - wx).abs() >= 6 {
                        break;
                    }
                }
            } else {
                let total: u64 = IDLE_MIX.iter().map(|m| m.1).sum();
                let mut r = rng.below(total);
                let mut name = "look";
                for (n, w) in IDLE_MIX {
                    if r < w {
                        name = n;
                        break;
                    }
                    r -= w;
                }
                act = Some((action(name), frame));
            }
        }
        if !asleep && last_sound.elapsed() < Duration::from_millis(1500) && frame >= next_note {
            note_now = if note_right { 1 } else { -1 };
            note_right = !note_right;
            next_note = frame + 10 + rng.below(6); // about one note a second
        }

        // Blink: eyes shut for 2 frames every 2.5-6 s.
        let mut mood = p.eyes;
        if asleep {
            mood = Mood::Shut;
        } else if blink > 0 {
            blink -= 1;
            mood = Mood::Shut;
        } else if frame >= next_blink {
            blink = 1;
            mood = Mood::Shut;
            next_blink = frame + 30 + rng.below(42);
        }
        if let Some(l) = p.look {
            look = l;
        }

        // --- the app window copies this frame ---
        if VIEW_OPEN.load(Ordering::Relaxed) {
            let e = match mood {
                Mood::Open => "open",
                Mood::Happy => "happy",
                Mood::Shut => "shut",
            };
            // The app has its own room to walk: -6..6 half-cells for WALK_MIN..WALK_MAX here.
            let w = ((wx - WALK_HOME) as f64 * 6.0 / ((WALK_MAX - WALK_MIN) / 2) as f64).round() as i32;
            let msg = format!(
                r#"{{"x":{},"y":{},"c":{},"al":{},"ar":{},"l":[{},{},{},{}],"e":"{e}","k":[{},{}],"s":{},"h":{},"w":{w},"z":{asleep}"#,
                p.x,
                p.y,
                p.crouch,
                p.al,
                p.ar,
                p.legs[0],
                p.legs[1],
                p.legs[2],
                p.legs[3],
                look.0,
                look.1,
                p.sprite.map_or(-1, |k| k as i32),
                p.hs
            );
            if msg != last_msg || frame.is_multiple_of(6) || note_now != 0 {
                if let Some(f) = SINK.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
                    f(format!(r#"{msg},"n":{note_now}}}"#));
                }
                last_msg = msg;
            }
        }

        let spent = tick.elapsed();
        let frame_time = Duration::from_millis(1000 / FPS);
        if spent < frame_time {
            std::thread::sleep(frame_time - spent);
        }
    }
}
