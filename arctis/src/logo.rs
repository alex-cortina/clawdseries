//! The app icon (window, taskbar, tray and the exe): the clawdseries ring logo.
//! The ring with the top and left bars and the small dot, with Clawd (12 x 8, as on claude.dev)
//! in the middle. Same geometry as the top-left logo in ui.html and art/clawd-ring-logo.html (v2):
//! the left bar ends inside the ring (no bump), and Clawd is small enough to have room around him.
//! The earlier icon (Clawd with a dark headset) is in art/icon-versions/.

const ORANGE: [u8; 3] = [217, 119, 87]; // Claude orange
const EYE: [u8; 3] = [20, 20, 19];

const CLAWD: [&str; 8] = [
    "..XXXXXXXX..",
    "..XXXXXXXX..",
    "XXXXXXXXXXXX",
    "XXXXXXXXXXXX",
    "..XXXXXXXX..",
    "..XXXXXXXX..",
    "..X.X..X.X..",
    "..X.X..X.X..",
];

// Geometry in the SVG's units. The icon shows the view box (505, 710) .. (1033, 1238).
const VIEW: (f32, f32, f32) = (505.0, 710.0, 528.0);
const C: (f32, f32) = (811.19, 1019.34);
const RING_OUT: f32 = 207.31; // 169.26 + 76.11 / 2
const RING_IN: f32 = 131.2; // 169.26 - 76.11 / 2
const STUB_R: f32 = 36.83; // bar width 73.66 / 2, round ends
const TOP_BAR: ((f32, f32), (f32, f32)) = ((811.0, 761.0), (811.0, 840.0));
const LEFT_BAR: ((f32, f32), (f32, f32)) = ((555.3, 1019.34), (640.0, 1019.34));
const DOT: (f32, f32, f32) = (616.0, 829.07, 38.06);
const CELL: f32 = 14.0;
const EYE_ROW: f32 = 1.33; // eyes sit 1.33 cells below Clawd's top, at columns 3 and 8

fn dist_to_segment(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (abx, aby) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * abx + (p.1 - a.1) * aby) / (abx * abx + aby * aby)).clamp(0.0, 1.0);
    ((p.0 - a.0 - abx * t).powi(2) + (p.1 - a.1 - aby * t).powi(2)).sqrt()
}

/// Color at a point in 0..1 icon space, or None for transparent.
fn sample(u: f32, v: f32) -> Option<[u8; 3]> {
    let (x, y) = (VIEW.0 + u * VIEW.2, VIEW.1 + v * VIEW.2);

    // Clawd, in grid cells from his top-left corner.
    let (gx, gy) = ((x - (C.0 - 6.0 * CELL)) / CELL, (y - (C.1 - 4.0 * CELL)) / CELL);
    if gx >= 0.0 && gy >= 0.0 {
        let in_eye_row = gy >= EYE_ROW && gy < EYE_ROW + 1.0;
        if in_eye_row && ((3.0..4.0).contains(&gx) || (8.0..9.0).contains(&gx)) {
            return Some(EYE);
        }
        if let Some(row) = CLAWD.get(gy as usize) {
            if row.as_bytes().get(gx as usize) == Some(&b'X') {
                return Some(ORANGE);
            }
        }
    }

    let d = ((x - C.0).powi(2) + (y - C.1).powi(2)).sqrt();
    if d < RING_IN {
        return None;
    }
    let ring = d <= RING_OUT;
    let top = dist_to_segment((x, y), TOP_BAR.0, TOP_BAR.1) <= STUB_R;
    let left = dist_to_segment((x, y), LEFT_BAR.0, LEFT_BAR.1) <= STUB_R;
    let dot = ((x - DOT.0).powi(2) + (y - DOT.1).powi(2)).sqrt() <= DOT.2;
    (ring || top || left || dot).then_some(ORANGE)
}

/// Renders the icon as RGBA, `size` x `size`, with 4x4 supersampling for smooth edges.
pub fn rgba(size: usize) -> Vec<u8> {
    const SS: usize = 4;
    let mut out = vec![0u8; size * size * 4];
    for py in 0..size {
        for px in 0..size {
            let (mut r, mut g, mut b, mut n) = (0u32, 0u32, 0u32, 0u32);
            for sy in 0..SS {
                for sx in 0..SS {
                    let x = (px as f32 + (sx as f32 + 0.5) / SS as f32) / size as f32;
                    let y = (py as f32 + (sy as f32 + 0.5) / SS as f32) / size as f32;
                    if let Some(c) = sample(x, y) {
                        r += c[0] as u32;
                        g += c[1] as u32;
                        b += c[2] as u32;
                        n += 1;
                    }
                }
            }
            if n > 0 {
                let i = (py * size + px) * 4;
                out[i] = (r / n) as u8;
                out[i + 1] = (g / n) as u8;
                out[i + 2] = (b / n) as u8;
                out[i + 3] = (n * 255 / (SS * SS) as u32) as u8;
            }
        }
    }
    out
}
