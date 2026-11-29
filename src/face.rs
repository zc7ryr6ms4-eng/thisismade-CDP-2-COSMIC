//! Grundlagen der Gerätefront des thisismade CDP-2: Layout, Klickflächen, Zustand.
//!
//! Koordinaten sind Geräteeinheiten: die Front ist DEV_W x DEV_H groß,
//! (0, 0) ist ihre linke obere Ecke. Gleiches Layout wie cdp-2 / CDP-2r.

use cosmic::iced::advanced::image::Handle;
use std::collections::HashSet;
use std::sync::OnceLock;
use std::time::Instant;

pub type Rgb = (f32, f32, f32);

pub const DEV_W: f64 = 1200.0;
pub const DEV_H: f64 = 660.0;
pub const MARGIN_X: f64 = 28.0;
pub const MARGIN_TOP: f64 = 24.0;
pub const MARGIN_BOTTOM: f64 = 40.0;
pub const CANVAS_W: f64 = DEV_W + 2.0 * MARGIN_X;
pub const CANVAS_H: f64 = DEV_H + MARGIN_TOP + MARGIN_BOTTOM;

// ----------------------------------------------------------------- Layout
pub const DISC_C: (f64, f64) = (320.0, 360.0);
pub const WELL_R: f64 = 272.0;
pub const DISC_R: f64 = 250.0;
pub const HUB_R: f64 = 62.0;

pub const DISPLAY: (f64, f64, f64, f64) = (630.0, 70.0, 540.0, 170.0);
pub const TOP_BTNS: [(&str, &str, f64); 6] = [
    ("data", "OPEN", 700.0),
    ("usb", "FILES", 772.0),
    ("cd", "CD", 844.0),
    ("output", "OUTPUT", 916.0),
    ("sync", "HELP", 988.0),
    ("power", "POWER", 1060.0),
];
pub const TOP_W: f64 = 64.0;
pub const TOP_Y: f64 = 18.0;
pub const TOP_H: f64 = 26.0;

pub const KEYS: [(&str, f64, f64); 12] = [
    ("1", 630.0, 270.0),
    ("2", 690.0, 270.0),
    ("3", 750.0, 270.0),
    ("4", 810.0, 270.0),
    ("5", 870.0, 270.0),
    ("T", 930.0, 270.0),
    ("6", 630.0, 326.0),
    ("7", 690.0, 326.0),
    ("8", 750.0, 326.0),
    ("9", 810.0, 326.0),
    ("0", 870.0, 326.0),
    ("C", 930.0, 326.0),
];
pub const KEY_W: f64 = 50.0;
pub const KEY_H: f64 = 44.0;
pub const ENTER: (f64, f64, f64, f64) = (990.0, 270.0, 70.0, 100.0);
pub const KNOB_C: (f64, f64) = (1120.0, 318.0);
pub const KNOB_R: f64 = 48.0;
pub const MEM: [(&str, &str, f64); 3] = [("cue1", "A", 630.0), ("cue2", "B", 712.0), ("cue3", "C", 794.0)];
pub const MEM_Y: f64 = 412.0;
pub const MEM_W: f64 = 72.0;
pub const MEM_H: f64 = 44.0;
pub const SHUTTLE: (f64, f64, f64, f64) = (890.0, 412.0, 170.0, 44.0);
pub const JOG_TRAVEL: f64 = 55.0;
pub const FADER_X: f64 = 1120.0;
pub const FADER_Y0: f64 = 446.0;
pub const FADER_Y1: f64 = 626.0;
pub const TRANSPORT: [(&str, f64, f64); 4] =
    [("prev", 630.0, 90.0), ("next", 730.0, 90.0), ("stop", 830.0, 90.0), ("play", 930.0, 130.0)];
pub const TR_Y: f64 = 482.0;
pub const TR_H: f64 = 82.0;
pub const SMALL: [(&str, &str, f64); 4] = [
    ("vs_display", "KEY LOCK", 630.0),
    ("repeat", "REPEAT", 742.0),
    ("shuffle", "SHUFFLE", 854.0),
    ("eject", "EJECT", 966.0),
];
pub const SMALL_Y: f64 = 590.0;
pub const SMALL_W: f64 = 94.0;
pub const SMALL_H: f64 = 34.0;

/// Cover-Bild, schon rund ausgeschnitten (RGBA mit Alpha-Maske).
#[derive(Clone)]
pub struct Cover {
    pub handle: Handle,
}

/// Alles, was die Front zum Zeichnen braucht.
#[derive(Default, Clone)]
pub struct DrawState {
    pub pressed: HashSet<String>,
    pub disc_loaded: bool,
    pub disc_angle: f64,
    pub disc_lines: Vec<String>,
    pub cover: Option<Cover>,
    pub mpris_led: bool,
    pub power_on: bool,
    pub vu_l: f64,
    pub vu_r: f64,
    pub vu_peaks: [f64; 2],
    pub main_text: String,
    pub vs_text: String,
    pub lv_text: String,
    pub stretch: bool,
    pub cue_set: [bool; 3],
    pub varispeed_norm: f64,
    pub level_norm: f64,
    pub jog: f64,
    pub repeat: i32,
    pub shuffle: bool,
    pub paused: bool,
    pub remain: bool,
    pub msg_mode: bool,
    pub title: String,
    /// Breite des Titels in Geräteeinheiten (für die Laufschrift)
    pub title_w: f64,
    pub resolution: String,
    pub resolution_w: f64,
    /// Sekunden seit Programmstart (Laufschrift)
    pub clock: f64,
}

enum Shape {
    Rect(f64, f64, f64, f64),
    Circle(f64, f64, f64),
}

fn hit_regions() -> Vec<(String, Shape)> {
    let mut r = Vec::new();
    for (rid, _t, x) in TOP_BTNS {
        r.push((rid.to_string(), Shape::Rect(x - 2.0, TOP_Y - 4.0, TOP_W + 4.0, TOP_H + 8.0)));
    }
    for (lab, x, y) in KEYS {
        r.push((format!("key_{lab}"), Shape::Rect(x - 3.0, y - 3.0, KEY_W + 6.0, KEY_H + 6.0)));
    }
    r.push(("enter".into(), Shape::Rect(ENTER.0, ENTER.1, ENTER.2, ENTER.3)));
    r.push(("level".into(), Shape::Circle(KNOB_C.0, KNOB_C.1, KNOB_R + 8.0)));
    for (rid, _t, x) in MEM {
        r.push((rid.to_string(), Shape::Rect(x - 3.0, MEM_Y - 3.0, MEM_W + 6.0, MEM_H + 6.0)));
    }
    let (x, y, w, h) = SHUTTLE;
    r.push(("jog".into(), Shape::Rect(x - 4.0, y - 18.0, w + 8.0, h + 22.0)));
    r.push((
        "varispeed".into(),
        Shape::Rect(FADER_X - 40.0, FADER_Y0 - 24.0, 80.0, FADER_Y1 - FADER_Y0 + 40.0),
    ));
    for (rid, x, w) in TRANSPORT {
        r.push((rid.to_string(), Shape::Rect(x - 3.0, TR_Y - 3.0, w + 6.0, TR_H + 6.0)));
    }
    for (rid, _t, x) in SMALL {
        r.push((rid.to_string(), Shape::Rect(x - 3.0, SMALL_Y - 3.0, SMALL_W + 6.0, SMALL_H + 6.0)));
    }
    let (dx, dy, dw, dh) = DISPLAY;
    r.push(("main_display".into(), Shape::Rect(dx, dy, dw, dh)));
    r.push(("disc".into(), Shape::Circle(DISC_C.0, DISC_C.1, DISC_R)));
    r
}

/// Welche Bedienfläche liegt unter (x, y)? (Geräteeinheiten)
pub fn hit(x: f64, y: f64) -> Option<&'static str> {
    static REGIONS: OnceLock<Vec<(String, Shape)>> = OnceLock::new();
    for (rid, shape) in REGIONS.get_or_init(hit_regions) {
        let inside = match *shape {
            Shape::Rect(rx, ry, rw, rh) => rx <= x && x <= rx + rw && ry <= y && y <= ry + rh,
            Shape::Circle(cx, cy, r) => (x - cx).powi(2) + (y - cy).powi(2) <= r * r,
        };
        if inside {
            return Some(rid.as_str());
        }
    }
    None
}

/// Skalierung und Versatz, mit denen die Front in eine Fläche w x h passt.
/// Ergebnis: (s, ox, oy); Bildschirm = (dev + MARGIN) * s + o
pub fn fit(w: f64, h: f64) -> (f64, f64, f64) {
    let s = (w / CANVAS_W).min(h / CANVAS_H).max(0.05);
    (s, (w - CANVAS_W * s) / 2.0, (h - CANVAS_H * s) / 2.0)
}

/// Bildschirmpunkt (relativ zur Zeichenfläche) → Geräteeinheiten
pub fn to_dev(x: f64, y: f64, w: f64, h: f64) -> (f64, f64) {
    let (s, ox, oy) = fit(w, h);
    ((x - ox) / s - MARGIN_X, (y - oy) / s - MARGIN_TOP)
}

/// Python-`round()` (halbe Werte zur geraden Zahl)
pub fn pyround(x: f64) -> i64 {
    x.round_ties_even() as i64
}

/// Sekunden seit Programmstart (monoton)
pub fn now() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Align {
    Left,
    Center,
    Right,
}

// ----------------------------------------------------------------- 7 Segmente
fn seg(c: char) -> Option<&'static str> {
    Some(match c {
        '0' => "abcdef",
        '1' => "bc",
        '2' => "abged",
        '3' => "abgcd",
        '4' => "fgbc",
        '5' => "afgcd",
        '6' => "afgedc",
        '7' => "abc",
        '8' => "abcdefg",
        '9' => "abcdfg",
        '-' => "g",
        ' ' => "",
        '_' => "d",
        'A' => "abcefg",
        'b' => "cdefg",
        'C' => "adef",
        'c' => "deg",
        'd' => "bcdeg",
        'E' => "adefg",
        'F' => "aefg",
        'G' => "acdef",
        'H' => "bcefg",
        'h' => "cefg",
        'I' => "ef",
        'i' => "e",
        'J' => "bcde",
        'L' => "def",
        'n' => "ceg",
        'o' => "cdeg",
        'O' => "abcdef",
        'P' => "abefg",
        'q' => "abcfg",
        'r' => "eg",
        'S' => "afgcd",
        't' => "defg",
        'U' => "bcdef",
        'V' => "bcdef",
        'u' => "cde",
        'y' => "bcdfg",
        'Y' => "bcdfg",
        '=' => "dg",
        _ => return None,
    })
}

pub fn seg_char(ch: char) -> &'static str {
    let up = ch.to_uppercase().next().unwrap_or(ch);
    let lo = ch.to_lowercase().next().unwrap_or(ch);
    seg(ch).or_else(|| seg(up)).or_else(|| seg(lo)).unwrap_or("")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hits() {
        assert_eq!(hit(DISC_C.0, DISC_C.1), Some("disc"));
        assert_eq!(hit(940.0, 500.0), Some("play"));
        assert_eq!(hit(5.0, 5.0), None);
        assert_eq!(hit(1120.0, 318.0), Some("level"));
    }

    #[test]
    fn fit_roundtrip() {
        let (w, h) = (1000.0, 700.0);
        let (s, ox, oy) = fit(w, h);
        let (dx, dy) = to_dev((100.0 + MARGIN_X) * s + ox, (200.0 + MARGIN_TOP) * s + oy, w, h);
        assert!((dx - 100.0).abs() < 1e-9 && (dy - 200.0).abs() < 1e-9);
    }

    #[test]
    fn segments() {
        assert_eq!(seg_char('8'), "abcdefg");
        assert_eq!(seg_char('e'), "adefg");
        assert_eq!(seg_char('?'), "");
    }
}
