//! The app icon (window and taskbar): pixel Clawd (12 x 8, as on claude.dev) wearing a pixel headset.
//! Same art as the small Clawd in the top bar of ui.html.

const ORANGE: [u8; 3] = [217, 119, 87]; // Claude orange
const EYE: [u8; 3] = [20, 20, 19];
// Same dark headset as the big Clawd in the app (SET and SET_HI in ui.html).
const HEADSET: [u8; 3] = [46, 46, 43]; // #2e2e2b
const BAND_TOP: [u8; 3] = [85, 84, 79]; // #55544f, light strip on top of the band

// h = band top, H = headset, X = Clawd, E = eye. 12 x 10, centered in a 12 x 12 square.
const ART: [&str; 10] = [
    "...hhhhhh...",
    "..H......H..",
    ".HXXXXXXXXH.",
    ".HXEXXXXEXH.",
    "XXXXXXXXXXXX",
    "XXXXXXXXXXXX",
    "..XXXXXXXX..",
    "..XXXXXXXX..",
    "..X.X..X.X..",
    "..X.X..X.X..",
];
const GRID: f32 = 12.0;
const TOP: f32 = 1.0; // (12 - 10) / 2 empty rows above

/// Color at a point in 0..1 icon space, or None for transparent.
fn sample(u: f32, v: f32) -> Option<[u8; 3]> {
    let (c, r) = (u * GRID, v * GRID - TOP);
    if c < 0.0 || r < 0.0 {
        return None;
    }
    match ART.get(r as usize)?.as_bytes().get(c as usize)? {
        b'X' => Some(ORANGE),
        b'E' => Some(EYE),
        b'H' => Some(HEADSET),
        b'h' => Some(BAND_TOP),
        _ => None,
    }
}

/// Renders the icon as RGBA, `size` x `size`, with 4x4 supersampling for clean edges.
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
