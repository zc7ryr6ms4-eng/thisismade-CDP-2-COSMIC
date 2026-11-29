//! Gerätefront im minimalistischen Industrie-Stil: Weiß, Orange, feine Linien.
//!
//! Flache Flächen, Punktraster, kleine technische Beschriftungen mit Nummern,
//! runde Tasten – derselbe Look wie thisismade cdp-2 / CDP-2r, hier mit dem
//! Canvas von libcosmic (iced) gezeichnet.

use crate::face::*;
use crate::paint::{col, cola, Painter, SANS, SANS_BOLD};

const BODY: Rgb = (0.955, 0.955, 0.95);
const LINE: Rgb = (0.74, 0.74, 0.75);
const DOT: Rgb = (0.80, 0.80, 0.81);
const TXT_M: Rgb = (0.12, 0.12, 0.13);
const TXT_DIM: Rgb = (0.50, 0.50, 0.52);
const KEY: Rgb = (0.985, 0.985, 0.98);
const KEY_HI: Rgb = (0.90, 0.90, 0.90);
const ORANGE: Rgb = (1.0, 0.40, 0.0);
const ORANGE_DIM: Rgb = (0.86, 0.80, 0.75);
const SEG_ON: Rgb = (1.0, 0.13, 0.08);
const SEG_OFF: Rgb = (0.20, 0.04, 0.035);
const HOT_ON: Rgb = (1.0, 0.62, 0.14);
const HOT_OFF: Rgb = (0.20, 0.11, 0.03);
const BLACK: Rgb = (0.0, 0.0, 0.0);

/// Flache runde Taste; gedrückt = orange.
fn round_key(p: &mut Painter, cx: f64, cy: f64, r: f64, pressed: bool, fill: Rgb) {
    p.fill_circle(cx, cy, r, col(if pressed { ORANGE } else { fill }));
    p.stroke_circle(cx, cy, r, if pressed { ORANGE } else { LINE }, 1.0);
}

#[allow(clippy::too_many_arguments)]
fn square_key(p: &mut Painter, x: f64, y: f64, w: f64, h: f64, pressed: bool, fill: Rgb, r: f64) {
    p.fill_rrect(x, y, w, h, r, col(if pressed { ORANGE } else { fill }));
    p.stroke_rrect(x, y, w, h, r, if pressed { ORANGE } else { LINE }, 1.0);
}

fn led(p: &mut Painter, x: f64, y: f64, on: bool) {
    p.fill_rect(x - 3.0, y - 3.0, 6.0, 6.0, col(if on { ORANGE } else { ORANGE_DIM }));
}

// ----------------------------------------------------------------- Gesamtbild
/// Unveränderliche Teile (werden zwischengespeichert)
pub fn draw_static(p: &mut Painter) {
    // Gehäuse: eine flache Platte mit weichem Schatten
    p.fill_rrect(0.0, 6.0, DEV_W, DEV_H, 14.0, cola(BLACK, 0.18));
    p.fill_rrect(0.0, 0.0, DEV_W, DEV_H, 14.0, col(BODY));
    p.stroke_rrect(0.0, 0.0, DEV_W, DEV_H, 14.0, (0.80, 0.80, 0.81), 1.2);

    // Punktraster auf der linken Hälfte
    let (dcx, dcy) = DISC_C;
    for j in (13..(DEV_H as i64 - 8)).step_by(16) {
        for i in (13..600i64).step_by(16) {
            let (fi, fj) = (i as f64, j as f64);
            if (fi - dcx).powi(2) + (fj - dcy).powi(2) < (WELL_R + 10.0).powi(2) {
                continue;
            }
            p.fill_circle(fi, fj, 1.1, col(DOT));
        }
    }

    // Trennlinie und Raster-Linien des Bedienfelds
    p.line(610.0, 14.0, 610.0, DEV_H - 14.0, LINE, 1.0);
    p.line(620.0, 255.0, DEV_W - 14.0, 255.0, LINE, 1.0);
    p.line(620.0, 392.0, DEV_W - 14.0, 392.0, LINE, 1.0);
    p.line(620.0, 578.0, 1075.0, 578.0, LINE, 1.0);
    p.line(1075.0, 255.0, 1075.0, DEV_H - 14.0, LINE, 1.0);

    // Name und Modell
    p.text("thisismade", 30.0, 44.0, 24.0, TXT_M, Align::Left, SANS_BOLD);
    p.mono("CDP-2 / COMPACT DISC PLAYER", 31.0, 62.0, 10.0, TXT_DIM, Align::Left);
    p.stroke_rrect(500.0, 34.0, 74.0, 14.0, 7.0, ORANGE, 1.0);
    p.mono("COSMIC", 537.0, 45.0, 9.0, ORANGE, Align::Center);

    // Teller: flache Mulde mit Rillen
    let (cx, cy) = DISC_C;
    p.fill_circle(cx, cy, WELL_R, col((0.90, 0.90, 0.895)));
    p.stroke_circle(cx, cy, WELL_R, LINE, 1.0);
    for rr in (80..(WELL_R as i64 - 6)).step_by(18) {
        p.stroke_circle(cx, cy, rr as f64, (0.84, 0.84, 0.84), 1.0);
    }
    for k in 0..12 {
        let a = 2.0 * std::f64::consts::PI * k as f64 / 12.0;
        p.line(
            cx + a.cos() * (WELL_R - 10.0),
            cy + a.sin() * (WELL_R - 10.0),
            cx + a.cos() * (WELL_R - 2.0),
            cy + a.sin() * (WELL_R - 2.0),
            TXT_DIM,
            1.0,
        );
    }

    // Display
    let (x, y, w, h) = DISPLAY;
    p.fill_rrect(x - 4.0, y - 4.0, w + 8.0, h + 8.0, 8.0, col((0.06, 0.05, 0.045)));
    p.stroke_rrect(x - 4.0, y - 4.0, w + 8.0, h + 8.0, 8.0, (0.55, 0.55, 0.56), 1.0);

    // Nummerierte Beschriftungen
    for (t, tx, ty) in [
        ("01  NUMBER", 630.0, 266.0),
        ("02  VOLUME", 1086.0, 268.0),
        ("03  MEMORY", 630.0, 406.0),
        ("04  SHUTTLE", 890.0, 406.0),
        ("05  TRANSPORT", 630.0, 476.0),
        ("06  TEMPO", 1086.0, 406.0),
        ("07  MODE", 630.0, 588.0),
    ] {
        p.mono(t, tx, ty, 9.0, TXT_DIM, Align::Left);
    }
}

/// Alles, was sich bewegt oder leuchtet
pub fn draw_dynamic(p: &mut Painter, st: &DrawState) {
    let pr_set = &st.pressed;
    let on = st.power_on;

    // obere Textknöpfe
    for (rid, t, x) in TOP_BTNS {
        let pr = pr_set.contains(rid);
        p.fill_rrect(x, TOP_Y, TOP_W, TOP_H - 2.0, 12.0, col(if pr { ORANGE } else { BODY }));
        p.stroke_rrect(x, TOP_Y, TOP_W, TOP_H - 2.0, 12.0, if pr || rid == "power" { ORANGE } else { LINE }, 1.0);
        let c = if pr {
            BODY
        } else if rid == "power" {
            ORANGE
        } else {
            TXT_M
        };
        p.mono(&t.to_lowercase(), x + TOP_W / 2.0, TOP_Y + 16.0, 10.0, c, Align::Center);
    }
    led(p, 1146.0, 31.0, st.mpris_led && on);
    p.mono("mpris", 1155.0, 35.0, 8.0, TXT_DIM, Align::Left);

    // Disc
    if st.disc_loaded {
        disc(p, st);
    } else {
        p.rotated(DISC_C.0, DISC_C.1, st.disc_angle, spindle);
        p.mono("no disc", DISC_C.0, DISC_C.1 + 70.0, 13.0, TXT_M, Align::Center);
        p.mono("open / files / drop", DISC_C.0, DISC_C.1 + 90.0, 10.0, TXT_DIM, Align::Center);
    }

    display(p, st);

    // Ziffernblock: runde Tasten
    for (lab, x, y) in KEYS {
        let kid = format!("key_{lab}");
        let (cx, cy) = (x + KEY_W / 2.0, y + KEY_H / 2.0 + 6.0);
        let pr = pr_set.contains(&kid);
        round_key(p, cx, cy, 19.0, pr, if lab == "T" || lab == "C" { KEY_HI } else { KEY });
        let t = match lab {
            "T" => "time",
            "C" => "clr",
            other => other,
        };
        let one = t.chars().count() == 1;
        p.mono(
            t,
            cx,
            cy + if one { 5.0 } else { 3.5 },
            if one { 15.0 } else { 10.0 },
            if pr { BODY } else { TXT_M },
            Align::Center,
        );
    }
    let (x, y, w, h) = ENTER;
    let pe = pr_set.contains("enter");
    square_key(p, x, y + 12.0, w, h - 14.0, pe, KEY_HI, 10.0);
    p.mono(
        "enter",
        x + w / 2.0,
        y + 12.0 + (h - 14.0) / 2.0 + 4.0,
        11.0,
        if pe { BODY } else { ORANGE },
        Align::Center,
    );

    knob(p, st.level_norm);

    // Memory A/B/C
    for (i, (rid, t, x)) in MEM.iter().enumerate() {
        let pr = pr_set.contains(*rid);
        square_key(p, *x, MEM_Y + 2.0, MEM_W, MEM_H - 6.0, pr, KEY, 8.0);
        p.mono(&t.to_lowercase(), x + 16.0, MEM_Y + 28.0, 15.0, if pr { BODY } else { TXT_M }, Align::Left);
        led(p, x + MEM_W - 14.0, MEM_Y + 19.0, st.cue_set[i] && on);
    }

    // Shuttle: Linie mit orangem Schieber
    let (x, y, w, h) = SHUTTLE;
    let cy = y + h / 2.0 + 2.0;
    p.line(x, cy, x + w, cy, LINE, 2.0);
    for k in -3i32..4 {
        let kx = x + w / 2.0 + k as f64 * w / 7.0;
        p.line(kx, cy - 6.0, kx, cy + 6.0, if k != 0 { TXT_DIM } else { ORANGE }, 1.0);
    }
    p.mono("rew", x, y + h + 12.0, 9.0, TXT_DIM, Align::Left);
    p.mono("ff", x + w, y + h + 12.0, 9.0, TXT_DIM, Align::Right);
    let jx = x + w / 2.0 + st.jog * JOG_TRAVEL;
    p.fill_rect(jx - 10.0, cy - 12.0, 20.0, 24.0, col(ORANGE));

    fader(p, st.varispeed_norm);

    // Laufwerk
    for (rid, x, w) in TRANSPORT {
        let pr = pr_set.contains(rid);
        let play = rid == "play";
        square_key(p, x, TR_Y + 6.0, w, TR_H - 12.0, pr, if play { ORANGE } else { KEY }, 12.0);
        let c = if pr || play { BODY } else { TXT_M };
        icon(p, rid, x + w / 2.0, TR_Y + TR_H / 2.0, c);
    }

    // Modus-Tasten
    for (rid, t, x) in SMALL {
        let ledv: Option<bool> = match rid {
            "vs_display" => Some(st.stretch),
            "repeat" => Some(st.repeat > 0),
            "shuffle" => Some(st.shuffle),
            _ => None,
        };
        let pr = pr_set.contains(rid);
        p.fill_rrect(x, SMALL_Y + 12.0, SMALL_W, SMALL_H - 8.0, 13.0, col(if pr { ORANGE } else { BODY }));
        p.stroke_rrect(x, SMALL_Y + 12.0, SMALL_W, SMALL_H - 8.0, 13.0, if pr { ORANGE } else { LINE }, 1.0);
        p.mono(
            &t.to_lowercase(),
            x + SMALL_W / 2.0 - if ledv.is_some() { 6.0 } else { 0.0 },
            SMALL_Y + 29.0,
            9.0,
            if pr { BODY } else { TXT_M },
            Align::Center,
        );
        if let Some(v) = ledv {
            led(p, x + SMALL_W - 12.0, SMALL_Y + 25.0, v && on);
        }
    }

    if !on {
        p.fill_rrect(0.0, 0.0, DEV_W, DEV_H, 14.0, cola(BLACK, 0.12));
    }
}

fn spindle(p: &mut Painter) {
    p.fill_circle(0.0, 0.0, 26.0, col((0.86, 0.86, 0.86)));
    p.stroke_circle(0.0, 0.0, 26.0, LINE, 1.0);
    p.fill_circle(0.0, 0.0, 7.0, col(ORANGE));
}

fn clip_chars(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

fn disc(p: &mut Painter, st: &DrawState) {
    let (cx, cy) = DISC_C;
    // Schatten dreht sich nicht mit
    p.fill_circle(cx, cy + 2.0, DISC_R, cola(BLACK, 0.10));
    p.rotated(cx, cy, st.disc_angle, |p| {
        p.fill_circle(0.0, 0.0, DISC_R, col((0.995, 0.995, 0.99)));
        if let Some(cover) = st.cover.as_ref() {
            let r = DISC_R - 2.0;
            p.image(-r, -r, 2.0 * r, 2.0 * r, &cover.handle);
            p.stroke_circle(0.0, 0.0, DISC_R, LINE, 1.0);
        } else {
            p.stroke_circle(0.0, 0.0, DISC_R, LINE, 1.0);
            let ink = (0.10, 0.10, 0.11);
            for rr in [DISC_R - 14.0, HUB_R + 30.0] {
                p.stroke_circle(0.0, 0.0, rr, (0.80, 0.80, 0.81), 1.0);
            }
            let lines = &st.disc_lines;
            if let Some(first) = lines.first() {
                p.text(&clip_chars(first, 22).to_lowercase(), -150.0, -120.0, 22.0, ink, Align::Left, SANS_BOLD);
            }
            for (i, ln) in lines.iter().skip(1).take(4).enumerate() {
                p.mono(
                    &clip_chars(ln, 30).to_lowercase(),
                    -150.0,
                    -96.0 + i as f64 * 15.0,
                    10.0,
                    (0.30, 0.30, 0.32),
                    Align::Left,
                );
            }
            p.mono("thisismade / cdp-2 cosmic", -150.0, 170.0, 10.0, ink, Align::Left);
            // orange Markierung, zeigt die Drehung
            p.fill_rect(DISC_R - 40.0, -5.0, 24.0, 10.0, col(ORANGE));
        }
        p.fill_circle(0.0, 0.0, HUB_R, col((0.93, 0.93, 0.93)));
        p.stroke_circle(0.0, 0.0, HUB_R, LINE, 1.0);
        spindle(p);
    });
}

fn knob(p: &mut Painter, value: f64) {
    // mittig im Kasten "02 VOLUME" (x 1075…1186, y 255…392), samt Skala
    let (cx, cy) = (1131.0, 331.0);
    let r = 33.0;
    for i in 0..31 {
        let a = (225.0 - 9.0 * i as f64).to_radians();
        let r0 = r + 5.0;
        let r1 = r + if i % 5 == 0 { 12.0 } else { 8.0 };
        let lit = i as f64 / 30.0 <= value + 1e-6;
        p.line(
            cx + a.cos() * r0,
            cy - a.sin() * r0,
            cx + a.cos() * r1,
            cy - a.sin() * r1,
            if lit { ORANGE } else { LINE },
            if i % 5 == 0 { 1.4 } else { 1.0 },
        );
    }
    p.fill_circle(cx, cy, r, col(KEY));
    p.stroke_circle(cx, cy, r, LINE, 1.0);
    let a = (225.0 - 270.0 * value.clamp(0.0, 1.0)).to_radians();
    p.line(
        cx + a.cos() * 10.0,
        cy - a.sin() * 10.0,
        cx + a.cos() * (r - 6.0),
        cy - a.sin() * (r - 6.0),
        ORANGE,
        3.0,
    );
}

fn fader(p: &mut Painter, value: f64) {
    let x = FADER_X;
    let (y0, y1) = (FADER_Y0 + 4.0, FADER_Y1 - 10.0);
    p.line(x, y0, x, y1, LINE, 2.0);
    for i in 0..11 {
        let y = y1 - i as f64 * (y1 - y0) / 10.0;
        p.line(
            x + 18.0,
            y,
            x + if i % 5 == 0 { 30.0 } else { 24.0 },
            y,
            if i == 5 { ORANGE } else { TXT_DIM },
            1.0,
        );
    }
    p.mono("+", x - 26.0, y0 + 8.0, 11.0, TXT_DIM, Align::Left);
    p.mono("-", x - 26.0, y1 + 2.0, 11.0, TXT_DIM, Align::Left);
    let cy = y1 - value.clamp(0.0, 1.0) * (y1 - y0);
    p.fill_rect(x - 16.0, cy - 9.0, 32.0, 18.0, col((0.16, 0.16, 0.17)));
    p.fill_rect(x - 16.0, cy - 1.0, 32.0, 2.0, col(ORANGE));
}

// ----------------------------------------------------------------- Symbole
fn icon(p: &mut Painter, kind: &str, cx: f64, cy: f64, color: Rgb) {
    let c = col(color);
    match kind {
        "prev" => {
            p.fill_rect(cx - 12.0, cy - 9.0, 3.0, 18.0, c);
            for dx in [0.0, 11.0] {
                p.fill_poly(&[(cx + 2.0 + dx, cy - 9.0), (cx - 8.0 + dx, cy), (cx + 2.0 + dx, cy + 9.0)], c);
            }
        }
        "next" => {
            for dx in [0.0, 11.0] {
                p.fill_poly(&[(cx - 13.0 + dx, cy - 9.0), (cx - 3.0 + dx, cy), (cx - 13.0 + dx, cy + 9.0)], c);
            }
            p.fill_rect(cx + 9.0, cy - 9.0, 3.0, 18.0, c);
        }
        "stop" => p.fill_rect(cx - 8.0, cy - 8.0, 16.0, 16.0, c),
        "play" => {
            p.fill_poly(&[(cx - 18.0, cy - 10.0), (cx - 4.0, cy), (cx - 18.0, cy + 10.0)], c);
            p.fill_rect(cx + 4.0, cy - 10.0, 4.0, 20.0, c);
            p.fill_rect(cx + 12.0, cy - 10.0, 4.0, 20.0, c);
        }
        _ => {}
    }
}

// ----------------------------------------------------------------- 7 Segmente
#[allow(clippy::too_many_arguments)]
fn digit(p: &mut Painter, x: f64, y: f64, w: f64, h: f64, ch: char, on_col: Rgb, off_col: Rgb) {
    let t = (w * 0.17).max(2.0);
    let sk = 0.08;
    let hh = h / 2.0;
    let lit = seg_char(ch);
    let pt = |px: f64, py: f64| (x + px + (h - py) * sk, y + py);
    let hseg = |px: f64, py: f64, l: f64| {
        [
            (px, py),
            (px + t / 2.0, py - t / 2.0),
            (px + l - t / 2.0, py - t / 2.0),
            (px + l, py),
            (px + l - t / 2.0, py + t / 2.0),
            (px + t / 2.0, py + t / 2.0),
        ]
    };
    let vseg = |px: f64, py: f64, l: f64| {
        [
            (px, py),
            (px + t / 2.0, py + t / 2.0),
            (px + t / 2.0, py + l - t / 2.0),
            (px, py + l),
            (px - t / 2.0, py + l - t / 2.0),
            (px - t / 2.0, py + t / 2.0),
        ]
    };
    let g = 1.0;
    let segs = [
        ('a', hseg(t / 2.0 + g, t / 2.0, w - t - 2.0 * g)),
        ('g', hseg(t / 2.0 + g, hh, w - t - 2.0 * g)),
        ('d', hseg(t / 2.0 + g, h - t / 2.0, w - t - 2.0 * g)),
        ('f', vseg(t / 2.0, t / 2.0 + g, hh - t / 2.0 - 2.0 * g)),
        ('e', vseg(t / 2.0, hh + g, hh - t / 2.0 - 2.0 * g)),
        ('b', vseg(w - t / 2.0, t / 2.0 + g, hh - t / 2.0 - 2.0 * g)),
        ('c', vseg(w - t / 2.0, hh + g, hh - t / 2.0 - 2.0 * g)),
    ];
    for (name, pts) in segs.iter() {
        let pts: Vec<(f64, f64)> = pts.iter().map(|(a, b)| pt(*a, *b)).collect();
        p.fill_poly(&pts, col(if lit.contains(*name) { on_col } else { off_col }));
    }
}

#[allow(clippy::too_many_arguments)]
fn digits(p: &mut Painter, text: &str, x: f64, y: f64, w: f64, h: f64, pitch: f64, on_col: Rgb, off_col: Rgb) {
    for (i, c) in text.chars().enumerate() {
        digit(p, x + i as f64 * pitch, y, w, h, c, on_col, off_col);
    }
}

fn display(p: &mut Painter, st: &DrawState) {
    let (x, y, w, _h) = DISPLAY;
    let on = st.power_on;
    let (on_col, off_col) = (SEG_ON, SEG_OFF);
    let l = |c: bool| if c && on { on_col } else { off_col };
    let (dw, dh, pitch) = (26.0, 46.0, 34.0);
    let main: Vec<char> = if !on {
        vec![' '; 12]
    } else {
        format!("{}            ", st.main_text).chars().take(12).collect()
    };
    let sub = |a: usize, b: usize| -> String { main[a..b].iter().collect() };
    if on && st.msg_mode {
        digits(p, &sub(0, 12), x + 18.0, y + 38.0, dw, dh, pitch, on_col, off_col);
    } else {
        p.text("TRACK", x + 18.0, y + 26.0, 10.0, l(true), Align::Left, SANS);
        p.text("TOTAL", x + 136.0, y + 26.0, 10.0, l(true), Align::Left, SANS);
        p.text("TIME", x + 254.0, y + 26.0, 10.0, l(true), Align::Left, SANS);
        digits(p, &sub(0, 3), x + 18.0, y + 38.0, dw, dh, pitch, on_col, off_col);
        digits(p, &sub(3, 6), x + 136.0, y + 38.0, dw, dh, pitch, on_col, off_col);
        digits(p, &sub(6, 9), x + 254.0, y + 38.0, dw, dh, pitch, on_col, off_col);
        for dy in [14.0, 32.0] {
            p.fill_circle(x + 362.0 + (46.0 - dy) * 0.08, y + 38.0 + dy, 3.0, col(l(true)));
        }
        digits(p, &sub(10, 12), x + 372.0, y + 38.0, dw, dh, pitch, on_col, off_col);
    }
    // Titel (Laufschrift bei langen Namen) und Auflösung
    if on && !st.msg_mode {
        title_line(p, st, x, y, w, l(true));
    }
    // Anzeigen rechts
    let ind = [
        (if st.repeat != 2 { "REPEAT" } else { "REPEAT 1" }, st.repeat > 0),
        ("SHUFFLE", st.shuffle),
        ("KEY LOCK", st.stretch),
        ("PAUSE", st.paused),
        ("REMAIN", st.remain),
    ];
    for (i, (t, a)) in ind.iter().enumerate() {
        p.text(t, x + w - 14.0, y + 26.0 + i as f64 * 15.0, 10.0, l(*a), Align::Right, SANS);
    }
    // untere Zeile: Tempo, Lautstärke, Pegel
    let by = y + 126.0;
    p.text("TEMPO", x + 18.0, by - 6.0, 10.0, l(true), Align::Left, SANS);
    digits(p, if on { &st.vs_text } else { "   " }, x + 18.0, by, 15.0, 26.0, 20.0, on_col, off_col);
    p.text("%", x + 84.0, by + 25.0, 12.0, l(true), Align::Left, SANS);
    p.text("VOL", x + 110.0, by - 6.0, 10.0, l(true), Align::Left, SANS);
    digits(p, if on { &st.lv_text } else { "   " }, x + 110.0, by, 15.0, 26.0, 20.0, on_col, off_col);
    let mx = x + 200.0;
    let n: i64 = 30;
    for (row, val) in [st.vu_l, st.vu_r].iter().enumerate() {
        let yy = by + 2.0 + row as f64 * 15.0;
        p.text(["L", "R"][row], mx, yy + 9.0, 10.0, l(true), Align::Left, SANS);
        let v = if on { *val } else { 0.0 };
        let lit = pyround(v.clamp(0.0, 1.0) * n as f64);
        let pv = if on { st.vu_peaks[row] } else { 0.0 };
        let pk = pyround(pv.clamp(0.0, 1.0) * n as f64);
        for i in 0..n {
            let hot = i >= n - 5;
            let c = if hot { HOT_ON } else { on_col };
            let off = if hot { HOT_OFF } else { off_col };
            let lit_now = i < lit || (pk != 0 && i == pk - 1);
            p.fill_rect(mx + 14.0 + i as f64 * 10.5, yy, 8.0, 10.0, col(if lit_now { c } else { off }));
        }
    }
}

fn title_line(p: &mut Painter, st: &DrawState, x: f64, y: f64, w: f64, c: Rgb) {
    let title = st.title.as_str();
    let res = st.resolution.as_str();
    let ty = y + 101.0;
    let rw = if res.is_empty() { 0.0 } else { st.resolution_w };
    if !res.is_empty() {
        p.text(res, x + w - 14.0, ty, 11.0, c, Align::Right, SANS_BOLD);
    }
    if title.is_empty() {
        return;
    }
    let box_x = x + 18.0;
    let box_w = w - 32.0 - rw - if res.is_empty() { 0.0 } else { 16.0 };
    let tw = st.title_w;
    if tw <= box_w {
        p.text(title, box_x, ty, 11.0, c, Align::Left, SANS_BOLD);
    } else {
        let gap = 50.0;
        let off = (st.clock * 28.0).rem_euclid(tw + gap);
        p.clipped(box_x, ty - 13.0, box_w, 18.0, |p| {
            for k in [0.0, 1.0] {
                p.text(title, box_x - off + k * (tw + gap), ty, 11.0, c, Align::Left, SANS_BOLD);
            }
        });
    }
}
