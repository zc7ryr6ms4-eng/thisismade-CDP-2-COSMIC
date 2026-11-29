//! thisismade CDP-2 COSMIC – CD-Deck-Musikplayer für den COSMIC-Desktop.
//!
//! COSMIC-Fassung des thisismade cdp-2: libcosmic (Epoch 1.12) für Fenster,
//! Kopfzeile, Menüs, Dialoge und Theme; GStreamer für die Wiedergabe.

mod app;
mod design;
mod engine;
mod face;
mod menu;
mod mpris;
mod paint;

use app::{App, Flags, APP_NAME, EXIT_CODE, HEADER_H, VERSION};
use cosmic::iced::{Limits, Size};
use std::process::ExitCode;
use std::sync::atomic::Ordering;

fn usage() {
    println!(
        "{APP_NAME} {VERSION}\n\n\
         Aufruf: thisismade-cdp-2-cosmic [Ordner | Dateien | Playlist.m3u | cdda://]\n\n\
         Ohne Angabe wird die letzte Playlist an der letzten Stelle fortgesetzt.\n\
         Bedienung: im Player F1 oder HELP."
    );
}

fn main() -> ExitCode {
    let mut args: Vec<String> = Vec::new();
    for a in std::env::args().skip(1) {
        match a.as_str() {
            "-h" | "--help" => {
                usage();
                return ExitCode::SUCCESS;
            }
            "-V" | "--version" => {
                println!("{APP_NAME} {VERSION}");
                return ExitCode::SUCCESS;
            }
            _ => args.push(a),
        }
    }

    if let Err(e) = gst::init() {
        eprintln!("GStreamer konnte nicht gestartet werden: {e}");
        return ExitCode::FAILURE;
    }

    let selftest = std::env::var("TMPLAYER_SELFTEST").ok().filter(|s| !s.is_empty());
    let settings = if selftest.is_some() { serde_json::json!({}) } else { app::load_settings_file() };
    let zoom = settings.get("zoom").and_then(|v| v.as_f64()).filter(|z| *z > 0.0).unwrap_or(0.75).clamp(0.3, 2.0);
    let size = Size::new((face::CANVAS_W * zoom) as f32, (face::CANVAS_H * zoom + HEADER_H) as f32);

    let cfg = cosmic::app::Settings::default()
        .size(size)
        .size_limits(Limits::NONE.min_width(420.0).min_height(300.0));

    let flags = Flags { args, settings, selftest };
    if let Err(e) = cosmic::app::run::<App>(cfg, flags) {
        eprintln!("{APP_NAME}: {e}");
        return ExitCode::FAILURE;
    }
    match EXIT_CODE.load(Ordering::SeqCst) {
        0 => ExitCode::SUCCESS,
        c => ExitCode::from(c.clamp(1, 255) as u8),
    }
}
