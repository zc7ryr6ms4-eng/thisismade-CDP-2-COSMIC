//! thisismade CDP-2 COSMIC – Anwendung (libcosmic) und Bedienlogik.
//!
//! Die Logik entspricht thisismade cdp-2 / CDP-2r; Fenster, Menüs, Dialoge,
//! Mediensteuerung und Ruhezustand laufen über COSMIC.

use crate::design;
use crate::engine::{probe_cd, Engine, Event as EngEvent, PlayState};
use crate::face::{self, now, pyround, Cover, DrawState, CANVAS_H, CANVAS_W, DISC_C, JOG_TRAVEL, MARGIN_TOP, MARGIN_X};
use crate::menu::{self, MenuAct, MenuState};
use crate::mpris::{self, Cmd, MetaSnap, MprisMsg, Snap};
use crate::paint::{self, Painter, SANS_BOLD};

use cosmic::app::{context_drawer, Core, Task};
use cosmic::iced::clipboard::mime::AllowedMimeTypes;
use cosmic::iced::keyboard::key::Named;
use cosmic::iced::keyboard::{Key, Modifiers};
use cosmic::iced::{event, keyboard, mouse, window, Length, Rectangle, Size, Subscription};
use cosmic::widget::about::About;
use cosmic::widget::canvas::{self, Canvas};
use cosmic::widget::menu::key_bind::KeyBind;
use cosmic::widget::{self, DndDestination};
use cosmic::{action, Application, ApplicationExt, Element};
use serde_json::{json, Value};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const APP_ID: &str = "io.github.thisismade.cdp2cosmic";
pub const APP_NAME: &str = "thisismade CDP-2 COSMIC";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const CFG_NAME: &str = "thisismade-cdp-2-cosmic";
pub const VS_MIN: i32 = 50;
pub const VS_MAX: i32 = 150;
/// ungefähre Höhe der COSMIC-Kopfzeile (für die Fenstergröße beim Zoomen)
pub const HEADER_H: f64 = 48.0;

pub const AUDIO_EXT: &[&str] = &[
    "mp3", "flac", "ogg", "oga", "opus", "wav", "wave", "aif", "aiff", "aifc", "m4a", "m4b", "mp4", "aac",
    "wma", "ape", "wv", "mka", "mpc", "tta", "ac3", "dsf", "dff", "spx", "caf", "mp2",
];
pub const PLAYLIST_EXT: &[&str] = &["m3u", "m3u8"];
const COVER_NAMES: &[&str] = &["cover", "folder", "front", "album", "albumart", "albumartsmall", "artwork"];

pub const SCRUB_NS_PER_TURN: f64 = 1.8e9; // eine Disc-Umdrehung = 1,8 s
const DISC_RPS: f64 = 0.55; // sichtbare Umdrehungen pro Sekunde bei 100 %

/// Rückgabewert des Prozesses (Selbsttest)
pub static EXIT_CODE: AtomicI32 = AtomicI32::new(0);

// ====================================================================== Typen
#[derive(Clone, Debug)]
pub struct Track {
    pub uri: String,
    pub title: String,
    pub path: Option<String>,
    pub album: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Info {
    pub uri: String,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub path: Option<String>,
    pub track: Option<u32>,
    pub codec: Option<String>,
    pub bitrate: Option<u32>,
    pub art_url: Option<String>,
}

/// Laufende Maus-Aktion
struct Act {
    seq: u64,
    id: String,
    btn: u8,
    shift: bool,
    /// Startpunkt (Geräteeinheiten)
    x0: f64,
    y0: f64,
    long_at: Option<f64>,
    long_done: bool,
    moved: f64,
    start: i32,
    prev_angle: f64,
    was_playing: bool,
    scrub: f64,
    last_seek: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Btn {
    Left,
    Middle,
    Right,
}

#[derive(Clone, Copy, Debug)]
pub enum PKind {
    Down(Btn),
    Move,
    Up,
    Scroll(f64),
}

/// Mausereignis der Gerätefront, schon in Geräteeinheiten
#[derive(Clone, Copy, Debug)]
pub struct Pointer {
    pub kind: PKind,
    pub x: f64,
    pub y: f64,
    pub shift: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ctx {
    Help,
    About,
}

/// text/uri-list beim Hineinziehen von Dateien
#[derive(Clone, Debug, Default)]
pub struct UriList(pub Vec<String>);

impl AllowedMimeTypes for UriList {
    fn allowed() -> Cow<'static, [String]> {
        Cow::Owned(vec!["text/uri-list".to_string()])
    }
}

impl TryFrom<(Vec<u8>, String)> for UriList {
    type Error = std::convert::Infallible;

    fn try_from(value: (Vec<u8>, String)) -> Result<Self, Self::Error> {
        let text = String::from_utf8_lossy(&value.0).to_string();
        Ok(UriList(
            text.lines()
                .map(|l| l.trim().trim_end_matches('\0').to_string())
                .filter(|l| !l.is_empty() && !l.starts_with('#'))
                .collect(),
        ))
    }
}

#[derive(Clone, Debug)]
pub enum Message {
    Tick,
    Pointer(Pointer),
    Key(Key, Key, Modifiers),
    /// Dateien/URIs (Drag & Drop, Dialog, Kommandozeile)
    Open(Vec<String>),
    Menu(MenuAct),
    CdProbed(u32, Option<String>),
    Mpris(MprisMsg),
    CloseContext,
    OpenUrl(String),
    Monitor(Option<Size>),
    Shot(Arc<window::Screenshot>),
    Closing,
    Noop,
}

pub struct Flags {
    pub args: Vec<String>,
    pub settings: Value,
    pub selftest: Option<String>,
}

struct SelfTest {
    path: String,
    stage: u8,
    t0: f64,
    pos1: i64,
    ok: bool,
}

// ====================================================================== Hilfen
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum NatPart {
    S(String),
    N(u128),
}

fn natkey(s: &str) -> Vec<NatPart> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut digit = false;
    for ch in s.to_lowercase().chars() {
        let d = ch.is_ascii_digit();
        if d != digit {
            if digit {
                out.push(NatPart::N(cur.parse().unwrap_or(u128::MAX)));
            } else {
                out.push(NatPart::S(std::mem::take(&mut cur)));
            }
            cur.clear();
            digit = d;
        }
        cur.push(ch);
    }
    if digit {
        out.push(NatPart::N(cur.parse().unwrap_or(u128::MAX)));
        out.push(NatPart::S(String::new()));
    } else {
        out.push(NatPart::S(cur));
    }
    out
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/tmp"))
}

fn xdg(var: &str, fallback: &str) -> PathBuf {
    match std::env::var_os(var) {
        Some(v) if !v.is_empty() && Path::new(&v).is_absolute() => PathBuf::from(v),
        _ => home().join(fallback),
    }
}

pub fn config_dir() -> PathBuf {
    let base = xdg("XDG_CONFIG_HOME", ".config");
    let d = base.join(CFG_NAME);
    if !d.join("settings.json").is_file() {
        // Einstellungen, Memory-Cues und Playlist der Rust- bzw. Python-Fassung übernehmen
        for old in ["thisismade-cdp-2r", "thisismade-cdp-2"] {
            let f = base.join(old).join("settings.json");
            if f.is_file() {
                let _ = std::fs::create_dir_all(&d);
                let _ = std::fs::copy(&f, d.join("settings.json"));
                break;
            }
        }
    }
    let _ = std::fs::create_dir_all(&d);
    d
}

fn cache_dir() -> PathBuf {
    let d = xdg("XDG_CACHE_HOME", ".cache").join(CFG_NAME);
    let _ = std::fs::create_dir_all(&d);
    d
}

pub fn settings_path() -> PathBuf {
    config_dir().join("settings.json")
}

pub fn load_settings_file() -> Value {
    std::fs::read_to_string(settings_path())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}))
}

pub fn uri_to_path(uri: &str) -> Option<String> {
    if !uri.starts_with("file://") {
        return None;
    }
    url::Url::parse(uri).ok()?.to_file_path().ok().map(|p| p.to_string_lossy().into_owned())
}

fn path_to_uri(p: &str) -> String {
    url::Url::from_file_path(p).map(|u| u.to_string()).unwrap_or_else(|_| format!("file://{p}"))
}

fn ext_of(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Cover laden: quadratisch zuschneiden, auf `size` skalieren und rund ausschneiden.
fn cover_from_bytes(data: &[u8], size: u32) -> Option<Cover> {
    let img = match image::load_from_memory(data) {
        Ok(i) => i,
        Err(e) => {
            eprintln!("Cover nicht lesbar: {e}");
            return None;
        }
    };
    let (w, h) = (img.width(), img.height());
    let s = w.min(h);
    if s == 0 {
        return None;
    }
    let sq = img.crop_imm((w - s) / 2, (h - s) / 2, s, s);
    let mut rgba = sq.resize_exact(size, size, image::imageops::FilterType::Triangle).to_rgba8();
    let c = size as f64 / 2.0;
    for (x, y, px) in rgba.enumerate_pixels_mut() {
        let d = ((x as f64 + 0.5 - c).powi(2) + (y as f64 + 0.5 - c).powi(2)).sqrt();
        let a = (c - d).clamp(0.0, 1.0); // weiche Kante
        px.0[3] = (px.0[3] as f64 * a) as u8;
    }
    Some(Cover { handle: cosmic::iced::advanced::image::Handle::from_rgba(size, size, rgba.into_raw()) })
}

pub fn launch(argv: &[&str]) -> bool {
    match std::process::Command::new(argv[0]).args(&argv[1..]).spawn() {
        Ok(_) => true,
        Err(e) => {
            eprintln!("Konnte nicht starten: {} {e}", argv.join(" "));
            false
        }
    }
}

/// Ruhezustand/Leerlauf verhindern, solange `true` anliegt (XDG-Inhibit-Portal).
async fn inhibit_task(mut rx: tokio::sync::watch::Receiver<bool>) {
    use ashpd::desktop::inhibit::{InhibitFlags, InhibitOptions, InhibitProxy};
    let proxy = match InhibitProxy::new().await {
        Ok(p) => p,
        Err(e) => {
            eprintln!("Inhibit-Portal nicht verfügbar: {e}");
            return;
        }
    };
    loop {
        if rx.wait_for(|v| *v).await.is_err() {
            break;
        }
        let req = proxy
            .inhibit(None, InhibitFlags::IDLE, InhibitOptions::default().set_reason("Musikwiedergabe"))
            .await;
        if let Err(e) = &req {
            eprintln!("Inhibit fehlgeschlagen: {e}");
        }
        if rx.wait_for(|v| !*v).await.is_err() {
            break;
        }
        if let Ok(r) = req {
            let _ = r.close().await;
        }
    }
}

// ====================================================================== App
pub struct App {
    core: Core,
    engine: Engine,
    mpris: Option<mpris::Handle>,
    tasks: Vec<Task<Message>>,

    tracks: Vec<Track>,
    order: Vec<usize>,
    opos: usize,
    index: i64,
    next_index: Option<usize>,
    cues: HashMap<String, [Option<i64>; 3]>,
    repeat: i32, // 0 aus, 1 alle, 2 einer
    shuffle: bool,
    time_mode: i32, // 0 vergangen, 1 Rest
    varispeed: i32,
    level: i32,
    entry: String,
    entry_time: f64,
    msg: String,
    msg_until: f64,
    power_on: bool,
    pressed: HashSet<String>,
    flash_keys: Vec<(String, f64)>,
    jog: f64,
    jog_held: bool,
    jog_acc: f64,
    disc_angle: f64,
    scrubbing: bool,
    vu: [f64; 2],
    vu_target: [f64; 2],
    peaks: [f64; 2],
    peak_t: [f64; 2],
    cover: Option<Cover>,
    art_url: Option<String>,
    disc_lines: Vec<String>,
    inhibit_tx: tokio::sync::watch::Sender<bool>,
    errors: usize,
    retry: Option<(f64, usize)>,
    vs_at: Option<f64>,
    quit_at: Option<f64>,
    settings: Value,
    zoom: f64,
    res_t: f64,
    res_cache: String,
    act: Option<Act>,
    act_seq: u64,
    last_knob: (String, f64),
    last_tick: Option<Instant>,
    last_save: f64,
    selftest: Option<SelfTest>,
    st_levels: u32,
    rng: u64,
    win_size: Option<(f64, f64)>,

    draw: DrawState,
    bg: canvas::Cache<cosmic::Renderer>,
    width_cache: HashMap<String, f64>,
    context: Option<Ctx>,
    about: About,
    key_binds: HashMap<KeyBind, MenuAct>,
}

impl Application for App {
    type Executor = cosmic::executor::Default;
    type Flags = Flags;
    type Message = Message;
    const APP_ID: &'static str = APP_ID;

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, flags: Flags) -> (Self, Task<Message>) {
        let engine = match Engine::new() {
            Ok(e) => e,
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        };
        let (inhibit_tx, rx) = tokio::sync::watch::channel(false);
        std::mem::drop(tokio::spawn(inhibit_task(rx)));

        let about = About::default()
            .name(APP_NAME)
            .icon(widget::icon::from_name(APP_ID))
            .version(VERSION)
            .author("thisismade")
            .comments("CD-Deck-Musikplayer für COSMIC: drehende Disc zum Scratchen, LED-Display mit Pegelanzeige, Tempo-Fader mit Key Lock, Memory-Cues und Shuttle.")
            .license("BSD-3-Clause")
            .license_url("https://opensource.org/license/bsd-3-clause")
            .links([
                ("Repository", "https://github.com/zc7ryr6ms4-eng/thisismade-CDP-2-COSMIC"),
                ("Fehler melden", "https://github.com/zc7ryr6ms4-eng/thisismade-CDP-2-COSMIC/issues"),
            ]);

        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15)
            | 1;

        let mut app = App {
            core,
            engine,
            mpris: None,
            tasks: Vec::new(),
            tracks: Vec::new(),
            order: Vec::new(),
            opos: 0,
            index: -1,
            next_index: None,
            cues: HashMap::new(),
            repeat: 0,
            shuffle: false,
            time_mode: 0,
            varispeed: 100,
            level: 80,
            entry: String::new(),
            entry_time: 0.0,
            msg: String::new(),
            msg_until: 0.0,
            power_on: true,
            pressed: HashSet::new(),
            flash_keys: Vec::new(),
            jog: 0.0,
            jog_held: false,
            jog_acc: 0.0,
            disc_angle: 0.0,
            scrubbing: false,
            vu: [0.0; 2],
            vu_target: [0.0; 2],
            peaks: [0.0; 2],
            peak_t: [0.0; 2],
            cover: None,
            art_url: None,
            disc_lines: Vec::new(),
            inhibit_tx,
            errors: 0,
            retry: None,
            vs_at: None,
            quit_at: None,
            settings: json!({}),
            zoom: 0.0,
            res_t: -10.0,
            res_cache: String::new(),
            act: None,
            act_seq: 0,
            last_knob: (String::new(), 0.0),
            last_tick: None,
            last_save: now(),
            selftest: None,
            st_levels: 0,
            rng: seed,
            win_size: None,
            draw: DrawState::default(),
            bg: canvas::Cache::new(),
            width_cache: HashMap::new(),
            context: None,
            about,
            key_binds: menu::key_binds(),
        };
        app.apply_settings(flags.settings);
        app.set_header_title(APP_NAME.to_string());
        let mut tasks: Vec<Task<Message>> = Vec::new();
        if let Some(id) = app.core.main_window_id() {
            tasks.push(app.set_window_title(APP_NAME.to_string(), id));
            if app.zoom <= 0.0 {
                tasks.push(window::monitor_size(id).map(|s| action::app(Message::Monitor(s))));
            }
        }

        if let Some(path) = flags.selftest {
            app.engine.use_fake_sink();
            app.open_any(&[path.clone()]);
            app.selftest = Some(SelfTest { path, stage: 1, t0: now(), pos1: 0, ok: false });
        } else if !flags.args.is_empty() {
            app.open_any(&flags.args);
        } else {
            app.restore_session();
        }
        app.pump();
        app.refresh();
        tasks.append(&mut app.tasks);
        (app, Task::batch(tasks))
    }

    fn header_start(&self) -> Vec<Element<'_, Message>> {
        if std::env::var_os("TMPLAYER_NO_MENU").is_some() {
            return vec![];
        }
        vec![menu::menu_bar(
            &self.key_binds,
            MenuState {
                repeat: self.repeat,
                shuffle: self.shuffle,
                stretch: self.engine.stretch(),
                power_on: self.power_on,
            },
        )]
    }

    fn context_drawer(&self) -> Option<context_drawer::ContextDrawer<'_, Message>> {
        if !self.core.window.show_context {
            return None;
        }
        match self.context? {
            Ctx::About => Some(context_drawer::about(
                &self.about,
                |u| Message::OpenUrl(u.to_string()),
                Message::CloseContext,
            )),
            Ctx::Help => {
                let mut col = widget::column::with_capacity(menu::HELP.len() * 2).spacing(12.0);
                for (head, lines) in menu::HELP {
                    let mut sec = widget::column::with_capacity(lines.len() + 1).spacing(4.0);
                    sec = sec.push(widget::text::heading(*head));
                    for l in *lines {
                        sec = sec.push(widget::text::body(*l));
                    }
                    col = col.push(sec);
                }
                Some(context_drawer::context_drawer(col, Message::CloseContext).title("Bedienung"))
            }
        }
    }

    fn on_close_requested(&self, _id: window::Id) -> Option<Message> {
        Some(Message::Closing)
    }

    fn on_window_resize(&mut self, _id: window::Id, width: f32, height: f32) {
        self.win_size = Some((width as f64, height as f64));
    }

    fn subscription(&self) -> Subscription<Message> {
        let fast = self.animating();
        Subscription::batch([
            cosmic::iced::time::every(Duration::from_millis(if fast { 20 } else { 250 })).map(|_| Message::Tick),
            event::listen_with(|ev, status, _id| match ev {
                cosmic::iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modified_key, modifiers, .. })
                    if status == event::Status::Ignored =>
                {
                    Some(Message::Key(key, modified_key, modifiers))
                }
                cosmic::iced::Event::Window(window::Event::FileDropped(paths)) => {
                    Some(Message::Open(paths.iter().map(|p| p.to_string_lossy().into_owned()).collect()))
                }
                _ => None,
            }),
            mpris::subscription(),
        ])
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tick => self.tick(),
            Message::Pointer(p) => self.on_pointer(p),
            Message::Key(k, mk, m) => self.on_key(k, mk, m),
            Message::Open(list) => {
                if !list.is_empty() {
                    self.open_any(&list);
                }
            }
            Message::Menu(a) => self.on_menu(a),
            Message::CdProbed(n, err) => self.on_cd(n, err),
            Message::Mpris(MprisMsg::Ready(h)) => {
                self.mpris = Some(h);
            }
            Message::Mpris(MprisMsg::Cmd(c)) => self.on_mpris(c),
            Message::CloseContext => {
                self.context = None;
                self.set_show_context(false);
            }
            Message::OpenUrl(u) => {
                launch(&["xdg-open", &u]);
            }
            Message::Monitor(s) => {
                if let Some(s) = s {
                    let z = ((s.height as f64 * 0.82 - HEADER_H) / CANVAS_H).clamp(0.35, 1.0);
                    self.set_zoom(z);
                }
            }
            Message::Shot(s) => self.on_shot(&s),
            Message::Closing => {
                if self.selftest.is_none() {
                    self.save_settings();
                }
                self.engine.unload();
                std::process::exit(0);
            }
            Message::Noop => {}
        }
        self.pump();
        self.refresh();
        Task::batch(std::mem::take(&mut self.tasks))
    }

    fn view(&self) -> Element<'_, Message> {
        let face = FaceView { st: &self.draw, bg: &self.bg };
        let c: Canvas<FaceView<'_>, Message, cosmic::Theme, cosmic::Renderer> =
            Canvas::new(face).width(Length::Fill).height(Length::Fill);
        DndDestination::for_data::<UriList>(c, |data, _action| match data {
            Some(UriList(list)) if !list.is_empty() => Message::Open(list),
            _ => Message::Noop,
        })
        .into()
    }
}

// ====================================================================== Gerätefront (Canvas)
struct FaceView<'a> {
    st: &'a DrawState,
    bg: &'a canvas::Cache<cosmic::Renderer>,
}

#[derive(Default)]
struct FaceState {
    down: bool,
    shift: bool,
}

impl FaceView<'_> {
    fn pointer(kind: PKind, p: cosmic::iced::Point, bounds: Rectangle, shift: bool) -> Message {
        let (x, y) = face::to_dev(p.x as f64, p.y as f64, bounds.width as f64, bounds.height as f64);
        Message::Pointer(Pointer { kind, x, y, shift })
    }
}

impl canvas::Program<Message, cosmic::Theme, cosmic::Renderer> for FaceView<'_> {
    type State = FaceState;

    fn update(
        &self,
        state: &mut FaceState,
        event: &canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        match event {
            canvas::Event::Keyboard(keyboard::Event::ModifiersChanged(m)) => {
                state.shift = m.shift();
                None
            }
            canvas::Event::Mouse(mouse::Event::ButtonPressed(b)) => {
                let p = cursor.position_in(bounds)?;
                let btn = match b {
                    mouse::Button::Left => Btn::Left,
                    mouse::Button::Right => Btn::Right,
                    mouse::Button::Middle => Btn::Middle,
                    _ => return None,
                };
                state.down = true;
                Some(canvas::Action::publish(Self::pointer(PKind::Down(btn), p, bounds, state.shift)).and_capture())
            }
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) if state.down => {
                let abs = cursor.position()?;
                let p = cosmic::iced::Point::new(abs.x - bounds.x, abs.y - bounds.y);
                Some(canvas::Action::publish(Self::pointer(PKind::Move, p, bounds, state.shift)))
            }
            canvas::Event::Mouse(mouse::Event::ButtonReleased(_)) if state.down => {
                state.down = false;
                let p = cursor
                    .position()
                    .map(|a| cosmic::iced::Point::new(a.x - bounds.x, a.y - bounds.y))
                    .unwrap_or(cosmic::iced::Point::new(-1.0e4, -1.0e4));
                Some(canvas::Action::publish(Self::pointer(PKind::Up, p, bounds, state.shift)))
            }
            canvas::Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                let p = cursor.position_in(bounds)?;
                let step = match delta {
                    mouse::ScrollDelta::Lines { x, y } => {
                        if y.abs() >= x.abs() {
                            *y as f64
                        } else {
                            *x as f64
                        }
                    }
                    mouse::ScrollDelta::Pixels { x, y } => {
                        (if y.abs() >= x.abs() { *y } else { *x }) as f64 / 20.0
                    }
                };
                Some(canvas::Action::publish(Self::pointer(PKind::Scroll(step), p, bounds, state.shift)).and_capture())
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        _state: &FaceState,
        renderer: &cosmic::Renderer,
        _theme: &cosmic::Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry<cosmic::Renderer>> {
        let (s, ox, oy) = face::fit(bounds.width as f64, bounds.height as f64);
        let (dx, dy) = (ox + MARGIN_X * s, oy + MARGIN_TOP * s);
        let bg = self.bg.draw(renderer, bounds.size(), |frame| {
            let mut p = Painter::new(frame, s, dx, dy);
            design::draw_static(&mut p);
        });
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        {
            let mut p = Painter::new(&mut frame, s, dx, dy);
            design::draw_dynamic(&mut p, self.st);
        }
        vec![bg, frame.into_geometry()]
    }

    fn mouse_interaction(&self, _state: &FaceState, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        let Some(p) = cursor.position_in(bounds) else { return mouse::Interaction::default() };
        let (x, y) = face::to_dev(p.x as f64, p.y as f64, bounds.width as f64, bounds.height as f64);
        match face::hit(x, y) {
            Some("disc") => mouse::Interaction::Grab,
            Some("jog") => mouse::Interaction::ResizingHorizontally,
            Some("varispeed") | Some("level") => mouse::Interaction::ResizingVertically,
            Some("sync") => mouse::Interaction::Help,
            Some(_) => mouse::Interaction::Pointer,
            None => mouse::Interaction::Idle,
        }
    }
}

// ====================================================================== Logik
impl App {
    fn task(&mut self, t: Task<Message>) {
        self.tasks.push(t);
    }

    fn rand_below(&mut self, n: usize) -> usize {
        // xorshift64*
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        (x.wrapping_mul(0x2545_F491_4F6C_DD1D) % n.max(1) as u64) as usize
    }

    /// Soll schnell neu gezeichnet werden?
    fn animating(&self) -> bool {
        let playing = self.engine.state() == PlayState::Playing && self.power_on;
        playing
            || self.engine.busy()
            || self.act.is_some()
            || self.scrubbing
            || self.jog.abs() > 0.001
            || !self.flash_keys.is_empty()
            || self.vu.iter().chain(self.peaks.iter()).any(|v| *v > 0.001)
            || self.vs_at.is_some()
            || self.quit_at.is_some()
            || self.selftest.is_some()
            || self.retry.is_some()
    }

    // ------------------------------------------------------------ Einstellungen
    fn apply_settings(&mut self, s: Value) {
        let num = |k: &str, d: f64| s.get(k).and_then(Value::as_f64).unwrap_or(d);
        self.level = (num("level", 80.0) as i32).clamp(0, 100);
        self.varispeed = (num("varispeed", 100.0) as i32).clamp(VS_MIN, VS_MAX);
        self.repeat = (num("repeat", 0.0) as i32).rem_euclid(3);
        self.shuffle = s.get("shuffle").and_then(Value::as_bool).unwrap_or(false);
        self.time_mode = (num("time_mode", 0.0) as i32).clamp(0, 1);
        self.zoom = num("zoom", 0.0);
        let mut cues = HashMap::new();
        if let Some(obj) = s.get("cues").and_then(Value::as_object) {
            for (k, v) in obj {
                if let Some(arr) = v.as_array() {
                    if arr.len() == 3 {
                        cues.insert(k.clone(), [arr[0].as_i64(), arr[1].as_i64(), arr[2].as_i64()]);
                    }
                }
            }
        }
        self.cues = cues;
        self.engine.set_volume((self.level as f64 / 100.0).powi(3));
        let stretch = s.get("stretch").and_then(Value::as_bool).unwrap_or(false);
        self.engine.set_stretch(stretch);
        self.engine.set_rate(self.varispeed as f64 / 100.0);
        self.settings = s;
    }

    fn current_zoom(&self) -> f64 {
        match self.win_size {
            Some((w, _)) if w > 0.0 => w / CANVAS_W,
            _ => {
                if self.zoom > 0.0 {
                    self.zoom
                } else {
                    0.75
                }
            }
        }
    }

    fn set_zoom(&mut self, z: f64) {
        let z = z.clamp(0.3, 2.0);
        self.zoom = z;
        if let Some(id) = self.core.main_window_id() {
            let size = Size::new((CANVAS_W * z) as f32, (CANVAS_H * z + HEADER_H) as f32);
            self.task(window::resize(id, size));
        }
    }

    fn save_settings(&mut self) {
        let cues: serde_json::Map<String, Value> = self
            .cues
            .iter()
            .filter(|(_, v)| v.iter().any(Option::is_some))
            .map(|(k, v)| (k.clone(), json!(v)))
            .collect();
        let uris: Vec<String> =
            self.tracks.iter().filter(|t| t.uri.starts_with("file://")).take(5000).map(|t| t.uri.clone()).collect();
        let s = json!({
            "level": self.level, "varispeed": self.varispeed, "repeat": self.repeat,
            "shuffle": self.shuffle, "time_mode": self.time_mode,
            "stretch": self.engine.stretch(), "cues": cues, "zoom": self.current_zoom(),
            "uris": uris, "index": self.index, "position": self.engine.position(),
        });
        let path = settings_path();
        let tmp = path.with_extension("json.tmp");
        let res = std::fs::write(&tmp, s.to_string()).and_then(|_| std::fs::rename(&tmp, &path));
        if let Err(e) = res {
            eprintln!("Einstellungen nicht gespeichert: {e}");
        }
        self.last_save = now();
    }

    fn restore_session(&mut self) {
        let s = &self.settings;
        let uris: Vec<String> = s
            .get("uris")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect())
            .unwrap_or_default();
        let idx = s.get("index").and_then(Value::as_i64).unwrap_or(0);
        let pos = s.get("position").and_then(Value::as_i64).unwrap_or(0);
        let uris: Vec<String> =
            uris.into_iter().filter(|u| uri_to_path(u).is_some_and(|p| Path::new(&p).exists())).collect();
        if uris.is_empty() {
            return;
        }
        self.set_tracks(uris.iter().map(|u| Self::track_for_uri(u)).collect(), false);
        if idx >= 0 && (idx as usize) < self.tracks.len() {
            self.play_index(idx as usize, false, pos);
        }
    }

    // ------------------------------------------------------------ Titel laden
    fn track_for_uri(uri: &str) -> Track {
        let p = uri_to_path(uri);
        let title = match &p {
            Some(p) => Path::new(p).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
            None => uri.to_string(),
        };
        Track { uri: uri.to_string(), title, path: p, album: None }
    }

    fn scan(path: &Path, out: &mut Vec<String>) {
        if path.is_dir() {
            let Ok(rd) = std::fs::read_dir(path) else { return };
            let mut entries: Vec<String> =
                rd.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
            entries.sort_by_cached_key(|e| natkey(e));
            let files: Vec<&String> = entries.iter().filter(|e| !e.starts_with('.')).collect();
            for e in &files {
                let full = path.join(e);
                if full.is_file() && AUDIO_EXT.contains(&ext_of(&full).as_str()) {
                    out.push(full.to_string_lossy().into_owned());
                }
            }
            for e in &files {
                let full = path.join(e);
                if full.is_dir() {
                    Self::scan(&full, out);
                }
            }
        } else if path.is_file() {
            let ext = ext_of(path);
            if AUDIO_EXT.contains(&ext.as_str()) {
                out.push(path.to_string_lossy().into_owned());
            } else if PLAYLIST_EXT.contains(&ext.as_str()) {
                let base = path.parent().map(Path::to_path_buf).unwrap_or_default();
                let Ok(bytes) = std::fs::read(path) else { return };
                for ln in String::from_utf8_lossy(&bytes).lines() {
                    let ln = ln.trim();
                    if ln.is_empty() || ln.starts_with('#') {
                        continue;
                    }
                    let ln = if ln.starts_with("file://") {
                        match uri_to_path(ln) {
                            Some(p) => p,
                            None => continue,
                        }
                    } else {
                        ln.to_string()
                    };
                    let p = Path::new(&ln);
                    let full = if p.is_absolute() { p.to_path_buf() } else { base.join(p) };
                    if full.is_file() {
                        out.push(full.to_string_lossy().into_owned());
                    }
                }
            }
        }
    }

    /// Pfade oder URIs öffnen (Kommandozeile, Dialog, Drag & Drop, MPRIS)
    fn open_any(&mut self, items: &[String]) {
        let mut paths = Vec::new();
        let mut others = Vec::new();
        for it in items {
            if it.starts_with("file://") {
                if let Some(p) = uri_to_path(it) {
                    Self::scan(Path::new(&p), &mut paths);
                }
            } else if it.contains("://") {
                others.push(it.clone());
            } else {
                let p = PathBuf::from(it);
                let p = if p.is_absolute() {
                    p
                } else {
                    std::env::current_dir().map(|d| d.join(&p)).unwrap_or(p)
                };
                Self::scan(&p, &mut paths);
            }
        }
        let mut tracks: Vec<Track> = paths.iter().map(|p| Self::track_for_uri(&path_to_uri(p))).collect();
        for u in others {
            if u.starts_with("cdda://") {
                self.open_cd();
                return;
            }
            let un = unescape(&u);
            let base = un.rsplit('/').next().unwrap_or("").to_string();
            let title = if base.is_empty() { u.clone() } else { base };
            tracks.push(Track { uri: u, title, path: None, album: None });
        }
        if !tracks.is_empty() {
            self.set_tracks(tracks, true);
        } else {
            self.flash("no AUdio", 1.0);
        }
    }

    fn set_tracks(&mut self, tracks: Vec<Track>, autoplay: bool) {
        self.engine.stop();
        let n = tracks.len();
        self.tracks = tracks;
        self.index = -1;
        self.entry.clear();
        self.make_order(None);
        self.flash(&format!("LoAd {n:3}"), 1.0);
        if autoplay {
            if let Some(f) = self.order.first().copied() {
                self.play_index(f, true, 0);
            }
        }
    }

    fn eject(&mut self) {
        self.engine.unload();
        self.tracks.clear();
        self.order.clear();
        self.index = -1;
        self.cover = None;
        self.art_url = None;
        self.disc_lines.clear();
        self.flash("EJECt", 1.0);
    }

    fn open_cd(&mut self) {
        self.flash("rEAd  cd", 15.0);
        self.task(cosmic::task::future(async move {
            let res = tokio::task::spawn_blocking(probe_cd).await;
            let (n, err) = res.unwrap_or((0, Some("CD-Prüfung abgebrochen".into())));
            action::app(Message::CdProbed(n, err))
        }));
    }

    fn on_cd(&mut self, n: u32, err: Option<String>) {
        if n > 0 {
            let tracks = (1..=n)
                .map(|i| Track {
                    uri: format!("cdda://{i}"),
                    title: format!("TRACK {i:02}"),
                    path: None,
                    album: Some("AUDIO CD".into()),
                })
                .collect();
            self.set_tracks(tracks, true);
            self.flash(&format!("cd   {n:3} tr"), 1.5);
        } else {
            self.flash("no  cd", 1.5);
            if let Some(e) = err {
                eprintln!("{e}");
            }
        }
    }

    fn open_folder_dialog(&mut self) {
        self.task(cosmic::task::future(async move {
            use cosmic::dialog::file_chooser;
            let d = file_chooser::open::Dialog::new().title("Ordner laden (OPEN)");
            match d.open_folder().await {
                Ok(r) => action::app(Message::Open(vec![r.url().to_string()])),
                Err(file_chooser::Error::Cancelled) => action::app(Message::Noop),
                Err(e) => {
                    eprintln!("Ordnerauswahl fehlgeschlagen: {e}");
                    action::app(Message::Noop)
                }
            }
        }));
    }

    fn open_files_dialog(&mut self) {
        self.task(cosmic::task::future(async move {
            use cosmic::dialog::file_chooser::{self, FileFilter};
            let mut flt = FileFilter::new("Audio und Playlists").mimetype("audio/*");
            for e in AUDIO_EXT.iter().chain(PLAYLIST_EXT.iter()) {
                flt = flt.glob(&format!("*.{e}"));
            }
            let d = file_chooser::open::Dialog::new().title("Dateien laden (FILES)").filter(flt);
            match d.open_files().await {
                Ok(r) => action::app(Message::Open(r.urls().iter().map(|u| u.to_string()).collect())),
                Err(file_chooser::Error::Cancelled) => action::app(Message::Noop),
                Err(e) => {
                    eprintln!("Dateiauswahl fehlgeschlagen: {e}");
                    action::app(Message::Noop)
                }
            }
        }));
    }

    fn open_output_settings(&mut self) {
        if !launch(&["cosmic-settings", "sound"]) && !launch(&["gnome-control-center", "sound"]) {
            self.flash("no  SEt", 1.0);
        }
    }

    fn show_context(&mut self, c: Ctx) {
        if self.context == Some(c) && self.core.window.show_context {
            self.context = None;
            self.set_show_context(false);
        } else {
            self.context = Some(c);
            self.set_show_context(true);
        }
    }

    fn make_order(&mut self, keep: Option<usize>) {
        let n = self.tracks.len();
        let mut order: Vec<usize> = (0..n).collect();
        if self.shuffle && n > 1 {
            for i in (1..n).rev() {
                let j = self.rand_below(i + 1);
                order.swap(i, j);
            }
            if let Some(k) = keep {
                if let Some(pos) = order.iter().position(|x| *x == k) {
                    order.remove(pos);
                    order.insert(0, k);
                }
            }
        }
        self.opos = keep.and_then(|k| order.iter().position(|x| *x == k)).unwrap_or(0);
        self.order = order;
    }

    fn has_tracks(&self) -> bool {
        !self.tracks.is_empty() && self.index >= 0
    }

    fn cur_index(&self) -> Option<usize> {
        if self.index >= 0 && (self.index as usize) < self.tracks.len() {
            Some(self.index as usize)
        } else {
            None
        }
    }

    // ------------------------------------------------------------ Transport
    fn play_index(&mut self, i: usize, play: bool, start_ns: i64) {
        let Some(uri) = self.tracks.get(i).map(|t| t.uri.clone()) else { return };
        self.index = i as i64;
        if let Some(p) = self.order.iter().position(|x| *x == i) {
            self.opos = p;
        }
        self.engine.load(&uri, play, start_ns);
        self.prepare_next();
        self.update_disc();
    }

    fn next_in_order(&self, wrap: bool) -> Option<usize> {
        if self.order.is_empty() {
            return None;
        }
        let mut p = self.opos + 1;
        if p >= self.order.len() {
            if !wrap {
                return None;
            }
            p = 0;
        }
        Some(self.order[p])
    }

    fn prev_in_order(&self) -> Option<usize> {
        if self.order.is_empty() {
            return None;
        }
        let p = if self.opos == 0 { self.order.len() - 1 } else { self.opos - 1 };
        Some(self.order[p])
    }

    fn prepare_next(&mut self) {
        let nxt = if self.repeat == 2 { self.cur_index() } else { self.next_in_order(self.repeat == 1) };
        self.next_index = nxt;
        let uri = nxt.and_then(|n| self.tracks.get(n).map(|t| t.uri.clone()));
        self.engine.set_next_uri(uri);
    }

    fn play(&mut self) {
        if !self.power_on {
            return;
        }
        if !self.has_tracks() {
            match self.order.first().copied() {
                Some(f) if !self.tracks.is_empty() => self.play_index(f, true, 0),
                _ => self.flash("no  dISC", 1.0),
            }
            return;
        }
        self.engine.play();
    }

    fn pause(&mut self) {
        self.engine.pause();
    }

    fn play_pause(&mut self) {
        if self.engine.state() == PlayState::Playing {
            self.pause();
        } else {
            self.play();
        }
    }

    fn stop(&mut self) {
        self.engine.stop();
    }

    fn next_track(&mut self) {
        if self.tracks.is_empty() {
            return;
        }
        if let Some(n) = self.next_in_order(true) {
            self.play_index(n, true, 0);
        }
    }

    fn prev_track(&mut self, force: bool) {
        if self.tracks.is_empty() {
            return;
        }
        if !force && self.engine.position() as f64 > 3e9 {
            self.seek_to(0);
            return;
        }
        if let Some(p) = self.prev_in_order() {
            self.play_index(p, true, 0);
        }
    }

    fn seek_to(&mut self, ns: i64) {
        self.engine.seek(ns);
    }

    fn seek_relative(&mut self, delta_ns: f64) {
        let target = (self.engine.position() as f64 + delta_ns) as i64;
        self.engine.seek(target);
    }

    fn jump_to_track(&mut self, n: usize) {
        if n >= 1 && n <= self.tracks.len() {
            self.play_index(n - 1, true, 0);
        } else {
            self.flash(&format!("Err  {n:3}"), 1.0);
        }
    }

    // ------------------------------------------------------------ Modi
    fn set_repeat(&mut self, r: i32) {
        self.repeat = r.rem_euclid(3);
        self.flash(["rEP  oFF", "rEP  ALL", "rEP  onE"][self.repeat as usize], 1.0);
        if self.has_tracks() {
            self.prepare_next();
        }
    }

    fn cycle_repeat(&mut self) {
        self.set_repeat(self.repeat + 1);
    }

    fn set_shuffle(&mut self, on: bool) {
        self.shuffle = on;
        self.make_order(self.cur_index());
        if self.has_tracks() {
            self.prepare_next();
        }
        self.flash(if on { "SHUF  on" } else { "SHUF  oFF" }, 1.0);
    }

    fn toggle_time_mode(&mut self) {
        self.time_mode = 1 - self.time_mode;
        self.flash(if self.time_mode == 0 { "ELAPSEd" } else { "rEnAIn" }, 0.8);
    }

    fn toggle_stretch(&mut self) {
        let on = !self.engine.stretch();
        self.engine.set_stretch(on);
        self.flash(if on { "LoCK  on" } else { "LoCK  oFF" }, 1.0);
    }

    fn set_varispeed(&mut self, v: i32, immediate: bool) {
        let v = v.clamp(VS_MIN, VS_MAX);
        if v == self.varispeed {
            return;
        }
        self.varispeed = v;
        if immediate {
            self.apply_varispeed();
        } else if self.vs_at.is_none() {
            self.vs_at = Some(now() + 0.11);
        }
    }

    fn apply_varispeed(&mut self) {
        self.vs_at = None;
        self.engine.set_rate(self.varispeed as f64 / 100.0);
    }

    fn set_level(&mut self, v: i32) {
        let v = v.clamp(0, 100);
        if v != self.level {
            self.level = v;
            self.engine.set_volume((v as f64 / 100.0).powi(3));
        }
    }

    fn toggle_power(&mut self) {
        self.power_on = !self.power_on;
        if !self.power_on {
            self.engine.pause();
        } else {
            self.flash("HELLo", 0.6);
        }
    }

    fn quit_app(&mut self) {
        self.flash("bYE", 0.4);
        if self.quit_at.is_none() {
            self.quit_at = Some(now() + 0.25);
        }
    }

    // ------------------------------------------------------------ Cue
    fn cues_now(&self) -> [Option<i64>; 3] {
        let Some(i) = self.cur_index() else { return [None; 3] };
        self.cues.get(&self.tracks[i].uri).copied().unwrap_or([None; 3])
    }

    fn set_cue_value(&mut self, i: usize, v: Option<i64>) {
        let Some(idx) = self.cur_index() else { return };
        let uri = self.tracks[idx].uri.clone();
        self.cues.entry(uri).or_insert([None; 3])[i] = v;
    }

    fn cue_press(&mut self, i: usize) {
        if !self.has_tracks() {
            self.flash("no  dISC", 1.0);
            return;
        }
        match self.cues_now()[i] {
            None => self.cue_set(i),
            Some(ns) => {
                self.seek_to(ns);
                if self.engine.state() != PlayState::Playing {
                    self.play();
                }
                self.flash(&format!("CUE {}", i + 1), 0.6);
            }
        }
    }

    fn cue_set(&mut self, i: usize) {
        if !self.has_tracks() {
            return;
        }
        let pos = self.engine.position();
        self.set_cue_value(i, Some(pos));
        self.flash(&format!("CUE {}  SEt", i + 1), 0.8);
    }

    fn cue_clear(&mut self, i: usize) {
        if self.has_tracks() {
            self.set_cue_value(i, None);
            self.flash(&format!("CUE {}  CLr", i + 1), 0.8);
        }
    }

    // ------------------------------------------------------------ Ziffernblock
    fn keypad(&mut self, k: &str) {
        let t = now();
        if k.len() == 1 && k.chars().all(|c| c.is_ascii_digit()) {
            if t - self.entry_time > 4.0 {
                self.entry.clear();
            }
            self.entry.push_str(k);
            let len = self.entry.chars().count();
            if len > 3 {
                self.entry = self.entry.chars().skip(len - 3).collect();
            }
            self.entry_time = t;
        } else if k == "T" {
            self.toggle_time_mode();
        } else if k == "C" {
            if !self.entry.is_empty() {
                self.entry.clear();
            } else {
                self.cycle_repeat();
            }
        }
    }

    fn keypad_long(&mut self, k: &str) {
        if k == "C" {
            self.set_shuffle(!self.shuffle);
        } else if k == "T" {
            self.toggle_stretch();
        }
    }

    fn enter(&mut self) {
        let entry = self.entry.clone();
        self.entry.clear();
        if !entry.is_empty() && now() - self.entry_time < 4.0 {
            self.jump_to_track(entry.parse().unwrap_or(0));
        } else {
            self.play_pause();
        }
    }

    // ------------------------------------------------------------ Engine-Events
    /// Ereignisse der Engine verarbeiten (auch Folge-Ereignisse)
    fn pump(&mut self) {
        for _ in 0..8 {
            let evs = self.engine.poll();
            if evs.is_empty() {
                break;
            }
            for ev in evs {
                self.on_engine(ev);
            }
        }
    }

    fn on_engine(&mut self, ev: EngEvent) {
        match ev {
            EngEvent::StateChanged => self.on_state(),
            EngEvent::TagsChanged => self.update_disc(),
            EngEvent::DurationChanged => {}
            EngEvent::Eos => self.on_eos(),
            EngEvent::GaplessAdvance => self.on_gapless(),
            EngEvent::Error(t) => self.on_error(&t),
            EngEvent::Level(l, r) => {
                self.vu_target = [l, r];
                self.st_levels += 1;
            }
            EngEvent::Seeked(ns) => {
                if let Some(m) = self.mpris.as_ref() {
                    m.seeked(ns / 1000);
                }
            }
        }
    }

    fn on_state(&mut self) {
        let playing = self.engine.state() == PlayState::Playing;
        let _ = self.inhibit_tx.send(playing);
        if playing {
            self.errors = 0;
        }
    }

    fn on_eos(&mut self) {
        if self.repeat == 2 {
            self.seek_to(0);
            self.engine.play();
            return;
        }
        match self.next_in_order(self.repeat == 1) {
            None => {
                self.engine.stop();
                if let Some(f) = self.order.first().copied() {
                    self.play_index(f, false, 0);
                    self.engine.stop();
                }
                self.flash("End", 1.2);
            }
            Some(n) => self.play_index(n, true, 0),
        }
    }

    fn on_gapless(&mut self) {
        if let Some(n) = self.next_index {
            self.index = n as i64;
            if let Some(p) = self.order.iter().position(|x| *x == n) {
                self.opos = p;
            }
        }
        self.prepare_next();
        self.update_disc();
    }

    fn on_error(&mut self, text: &str) {
        eprintln!("Wiedergabefehler: {text}");
        self.flash("Err", 1.2);
        self.errors += 1;
        if self.errors < self.tracks.len() {
            if let Some(n) = self.next_in_order(self.repeat == 1) {
                self.retry = Some((now() + 0.4, n));
            }
        }
    }

    // ------------------------------------------------------------ Disc-Aufdruck
    fn current_info(&self) -> Option<Info> {
        if !self.has_tracks() {
            return None;
        }
        let i = self.cur_index()?;
        let t = self.tracks[i].clone();
        let tg = self.engine.tags();
        Some(Info {
            uri: t.uri,
            title: tg.title.unwrap_or(t.title),
            artist: tg.artist,
            album: tg.album.or(t.album),
            path: t.path,
            track: tg.track,
            codec: tg.codec,
            bitrate: tg.bitrate,
            art_url: self.art_url.clone(),
        })
    }

    fn update_disc(&mut self) {
        let Some(info) = self.current_info() else { return };
        let mut lines: Vec<String> = vec![info.title.clone()];
        for v in [&info.artist, &info.album].into_iter().flatten() {
            if !v.is_empty() {
                lines.push(v.clone());
            }
        }
        lines.push(format!("TRACK {:02} / {:02}", self.index + 1, self.tracks.len()));
        if let Some(codec) = info.codec.as_ref().filter(|c| !c.is_empty()) {
            let br = match info.bitrate {
                Some(b) if b > 0 => format!(" {} KBPS", b / 1000),
                _ => String::new(),
            };
            lines.push(format!("{codec}{br}"));
        }
        self.disc_lines = lines
            .into_iter()
            .filter(|x| !x.is_empty())
            .map(|x| x.to_uppercase().chars().take(30).collect())
            .collect();

        let mut data = self.engine.cover();
        let mut url: Option<String> = None;
        if let Some(d) = data.as_ref() {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            d.hash(&mut h);
            let fname = cache_dir().join(format!("cover-{:016x}.img", h.finish()));
            if !fname.exists() {
                let _ = std::fs::write(&fname, d);
            }
            url = Some(path_to_uri(&fname.to_string_lossy()));
        } else if let Some(p) = info.path.as_ref() {
            if let Some(dir) = Path::new(p).parent() {
                if let Ok(rd) = std::fs::read_dir(dir) {
                    let mut names: Vec<String> =
                        rd.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
                    names.sort();
                    for e in names {
                        let ep = Path::new(&e);
                        let b = ep.file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
                        let ext = ext_of(ep);
                        if ["jpg", "jpeg", "png", "webp"].contains(&ext.as_str()) && COVER_NAMES.contains(&b.as_str()) {
                            let full = dir.join(&e);
                            url = Some(path_to_uri(&full.to_string_lossy()));
                            data = std::fs::read(&full).ok();
                            break;
                        }
                    }
                }
            }
        }
        if url != self.art_url {
            self.art_url = url;
            self.cover = data.as_deref().and_then(|d| cover_from_bytes(d, 640));
        }
    }

    // ------------------------------------------------------------ Anzeige
    fn flash(&mut self, text: &str, secs: f64) {
        self.msg = text.to_string();
        self.msg_until = now() + secs;
    }

    fn flash_key(&mut self, rid: &str) {
        self.pressed.insert(rid.to_string());
        self.flash_keys.push((rid.to_string(), now() + 0.12));
    }

    fn msg_active(&self) -> bool {
        !self.msg.is_empty() && now() < self.msg_until
    }

    fn display_main(&self) -> String {
        let t = now();
        let blink = (t * 2.0) as i64 % 2 == 0;
        if self.msg_active() {
            return self.msg.clone();
        }
        let ntracks = self.tracks.len();
        if ntracks == 0 {
            return "------------".into();
        }
        let mut tr = format!("{:03}", if self.index >= 0 { self.index + 1 } else { 0 });
        if !self.entry.is_empty() && t - self.entry_time < 4.0 {
            tr = if blink { format!("{:->3}", self.entry) } else { "   ".into() };
        }
        let idx = format!("{:03}", ntracks.min(999));
        let pos = self.engine.position();
        let dur = self.engine.duration();
        let (mut tm, ss);
        if self.time_mode == 1 && dur > 0 {
            let rem = (dur - pos).max(0) as f64 / 1e9;
            let total = (rem + 0.999) as i64;
            ss = total % 60;
            tm = format!("-{:02}", (total / 60).min(99));
        } else {
            let total = (pos as f64 / 1e9) as i64;
            ss = total % 60;
            tm = format!("{:03}", (total / 60).min(999));
        }
        let mut sec = format!("{ss:03}");
        if self.engine.state() == PlayState::Paused && !blink {
            tm = "   ".into();
            sec = "   ".into();
        }
        format!("{tr}{idx}{tm}{sec}")
    }

    fn title_text(&self) -> String {
        let Some(info) = self.current_info() else { return String::new() };
        let mut t = info.title.clone();
        if let Some(a) = info.artist.as_ref().filter(|a| !a.is_empty()) {
            t = format!("{a} – {t}");
        }
        t.to_uppercase()
    }

    fn measure(&mut self, s: &str) -> f64 {
        if s.is_empty() {
            return 0.0;
        }
        if let Some(w) = self.width_cache.get(s) {
            return *w;
        }
        let w = paint::text_width(s, 11.0, SANS_BOLD);
        if self.width_cache.len() > 256 {
            self.width_cache.clear();
        }
        self.width_cache.insert(s.to_string(), w);
        w
    }

    /// Zeichenzustand und MPRIS-Schnappschuss aktualisieren
    fn refresh(&mut self) {
        let t = now();
        if t - self.res_t > 1.0 {
            // Caps höchstens 1× pro Sekunde abfragen
            self.res_t = t;
            self.res_cache = if self.has_tracks() { self.engine.resolution() } else { String::new() };
        }
        let title = self.title_text();
        let title_w = self.measure(&title);
        let res = self.res_cache.clone();
        let resolution_w = self.measure(&res);
        let cues = self.cues_now();
        self.draw = DrawState {
            pressed: self.pressed.clone(),
            disc_loaded: !self.tracks.is_empty(),
            disc_angle: self.disc_angle,
            disc_lines: self.disc_lines.clone(),
            cover: self.cover.clone(),
            mpris_led: self.mpris.is_some(),
            power_on: self.power_on,
            vu_l: self.vu[0],
            vu_r: self.vu[1],
            vu_peaks: self.peaks,
            main_text: self.display_main(),
            vs_text: format!("{:03}", self.varispeed),
            lv_text: format!("{:03}", self.level),
            stretch: self.engine.stretch(),
            cue_set: [cues[0].is_some(), cues[1].is_some(), cues[2].is_some()],
            varispeed_norm: (self.varispeed - VS_MIN) as f64 / (VS_MAX - VS_MIN) as f64,
            level_norm: self.level as f64 / 100.0,
            jog: self.jog,
            repeat: self.repeat,
            shuffle: self.shuffle,
            paused: self.engine.state() == PlayState::Paused,
            remain: self.time_mode == 1,
            msg_mode: self.msg_active(),
            title,
            title_w,
            resolution: res,
            resolution_w,
            clock: t,
        };
        self.mpris_sync();
    }

    fn trackid(&self) -> String {
        format!("/io/github/thisismade/cdp2cosmic/track/{}", self.index.max(0))
    }

    fn mpris_sync(&self) {
        let Some(h) = self.mpris.as_ref() else { return };
        let has = self.has_tracks();
        let mut meta = MetaSnap { trackid: self.trackid(), ..Default::default() };
        if let Some(info) = self.current_info() {
            meta.length_us = (self.engine.duration() / 1000).max(0);
            meta.title = info.title;
            meta.artist = info.artist;
            meta.album = info.album;
            meta.url = Some(info.uri);
            meta.track_number = info.track.map(|n| n as i32);
            meta.art_url = info.art_url;
        }
        h.update(Snap {
            status: match self.engine.state() {
                PlayState::Stopped => 0,
                PlayState::Playing => 1,
                PlayState::Paused => 2,
            },
            repeat: self.repeat,
            rate: self.varispeed as f64 / 100.0,
            shuffle: self.shuffle,
            volume: self.level as f64 / 100.0,
            position_us: self.engine.position() / 1000,
            has_tracks: has,
            min_rate: VS_MIN as f64 / 100.0,
            max_rate: VS_MAX as f64 / 100.0,
            meta,
        });
    }

    // ------------------------------------------------------------ Takt
    fn tick(&mut self) {
        let inst = Instant::now();
        let dt = match self.last_tick {
            None => 0.0,
            Some(l) => inst.duration_since(l).as_secs_f64().min(0.1),
        };
        self.last_tick = Some(inst);
        let t = now();

        // Animation
        let playing = self.engine.state() == PlayState::Playing && self.power_on;
        if playing && !self.scrubbing {
            self.disc_angle += dt * 2.0 * PI * DISC_RPS * self.varispeed as f64 / 100.0;
            self.disc_angle = self.disc_angle.rem_euclid(2.0 * PI * 1000.0);
        }
        for i in 0..2 {
            let tgt = if playing { self.vu_target[i] } else { 0.0 };
            if tgt >= self.vu[i] {
                self.vu[i] = tgt;
            } else {
                self.vu[i] = tgt.max(self.vu[i] - dt * 1.6);
            }
            if self.vu[i] >= self.peaks[i] {
                self.peaks[i] = self.vu[i];
                self.peak_t[i] = t;
            } else if t - self.peak_t[i] > 0.8 {
                self.peaks[i] = (self.peaks[i] - dt * 0.7).max(0.0);
            }
        }
        if !playing {
            self.vu_target = [0.0, 0.0];
        }
        if !self.jog_held && self.jog.abs() > 0.001 {
            let mut j = self.jog * (1.0 - dt * 14.0).max(0.0);
            if j.abs() < 0.01 {
                j = 0.0;
            }
            self.jog = j;
        }

        // Shuttle: alle 50 ms spulen
        if self.jog_held {
            self.jog_acc += dt;
            while self.jog_acc >= 0.05 {
                self.jog_acc -= 0.05;
                let j = self.jog;
                if j.abs() > 0.08 && self.has_tracks() {
                    let speed = (j * j).copysign(j) * 16.0; // bis 16-fach
                    self.seek_relative(speed * 0.05 * 1e9);
                }
            }
        }

        // Zeitgeber
        if let Some(act) = self.act.as_mut() {
            if let Some(at) = act.long_at {
                if t >= at {
                    act.long_at = None;
                    act.long_done = true;
                    let id = act.id.clone();
                    self.on_long(&id);
                }
            }
        }
        let fk = std::mem::take(&mut self.flash_keys);
        for (rid, until) in fk {
            if t >= until {
                self.pressed.remove(&rid);
            } else {
                self.flash_keys.push((rid, until));
            }
        }
        if self.vs_at.is_some_and(|at| t >= at) {
            self.apply_varispeed();
        }
        if let Some((at, n)) = self.retry {
            if t >= at {
                self.retry = None;
                self.play_index(n, true, 0);
            }
        }
        if self.engine.state() == PlayState::Playing && t - self.last_save > 10.0 && self.selftest.is_none() {
            self.save_settings();
        }
        if self.quit_at.is_some_and(|at| t >= at) {
            self.quit_at = None;
            if self.selftest.is_none() {
                self.save_settings();
            }
            self.engine.unload();
            std::process::exit(0);
        }
        self.selftest_tick(t);
    }

    // ------------------------------------------------------------ Selbsttest (CI)
    /// TMPLAYER_SELFTEST=<audiodatei>: spielt die Datei ohne Soundkarte ab,
    /// prüft Wiedergabe, Pegel, Tempo, Cue und speichert einen Screenshot.
    fn selftest_tick(&mut self, t: f64) {
        let Some(st) = self.selftest.as_ref() else { return };
        let (stage, t0) = (st.stage, st.t0);
        match stage {
            // warten, bis wirklich gespielt wird (Fensteraufbau kann dauern), höchstens 15 s
            1 if t - t0 > 15.0 || (self.engine.state() == PlayState::Playing && self.engine.position() > 1_000_000_000) => {
                let p = self.engine.position();
                self.set_varispeed(130, true);
                self.cue_set(0);
                if let Some(st) = self.selftest.as_mut() {
                    st.pos1 = p;
                    st.stage = 2;
                    st.t0 = t;
                }
            }
            2 if t - t0 > 1.5 => {
                let pos2 = self.engine.position();
                let pos1 = self.selftest.as_ref().map(|s| s.pos1).unwrap_or(0);
                let (pos1_s, pos2_s) = (pos1 as f64 / 1e9, pos2 as f64 / 1e9);
                let cue = self.cues_now()[0].is_some();
                let ok = self.engine.state() == PlayState::Playing
                    && pos1_s > 0.5
                    && pos2_s > pos1_s
                    && self.st_levels > 5
                    && self.tracks.len() == 1
                    && cue;
                let res = json!({
                    "state": self.engine.state().as_str(), "pos1_s": pos1_s, "pos2_s": pos2_s,
                    "levels": self.st_levels, "tracks": self.tracks.len(),
                    "pitch": self.engine.has_pitch, "scaletempo": self.engine.has_scaletempo, "cue": cue,
                    "resolution": self.engine.resolution(), "title": self.title_text(),
                    "mpris": self.mpris.is_some(),
                    "file": self.selftest.as_ref().map(|s| s.path.clone()),
                });
                println!("SELFTEST {} {}", if ok { "OK" } else { "FAILED" }, res);
                println!(
                    "HEADER show={} title={:?} template={} content_container={}",
                    self.core.window.show_headerbar,
                    self.core.window.header_title,
                    self.core.window.use_template,
                    self.core.window.content_container
                );
                EXIT_CODE.store(if ok { 0 } else { 1 }, Ordering::SeqCst);
                if let Some(st) = self.selftest.as_mut() {
                    st.ok = ok;
                    st.stage = 3;
                    st.t0 = t;
                }
                if std::env::var_os("TMPLAYER_SELFTEST_HELP").is_some() {
                    self.show_context(Ctx::Help);
                } else if let Some(id) = self.core.main_window_id() {
                    self.task(window::screenshot(id).map(|s| action::app(Message::Shot(Arc::new(s)))));
                }
            }
            3 if std::env::var_os("TMPLAYER_SELFTEST_HELP").is_some() && t - t0 > 1.0 && t - t0 < 7.0 => {
                // Hilfe ist offen → jetzt Bildschirmfoto
                std::env::remove_var("TMPLAYER_SELFTEST_HELP");
                if let Some(id) = self.core.main_window_id() {
                    self.task(window::screenshot(id).map(|s| action::app(Message::Shot(Arc::new(s)))));
                }
            }
            3 if t - t0 > 8.0 => {
                eprintln!("Screenshot kam nicht an");
                self.finish_selftest();
            }
            _ => {}
        }
    }

    fn on_shot(&mut self, s: &window::Screenshot) {
        if self.selftest.is_some() {
            let out = std::env::var("TMPLAYER_SCREENSHOT").unwrap_or_else(|_| "screenshot.png".into());
            let (w, h) = (s.size.width, s.size.height);
            match image::RgbaImage::from_raw(w, h, s.rgba.to_vec()) {
                Some(img) => match img.save(&out) {
                    Ok(()) => println!("Screenshot gespeichert: {out} ({w}x{h})"),
                    Err(e) => eprintln!("Screenshot nicht gespeichert: {e}"),
                },
                None => eprintln!("Screenshot hat eine falsche Größe"),
            }
            self.finish_selftest();
        }
    }

    fn finish_selftest(&mut self) {
        if let Some(st) = self.selftest.as_mut() {
            if st.stage == 4 {
                return;
            }
            st.stage = 4;
        }
        self.engine.unload();
        // direkt beenden (wie cosmic-player): kein Abbau von GPU/Wayland-Objekten nötig
        std::process::exit(EXIT_CODE.load(Ordering::SeqCst));
    }

    // ------------------------------------------------------------ Menü und MPRIS
    fn on_menu(&mut self, a: MenuAct) {
        let needs_power = !matches!(
            a,
            MenuAct::Power
                | MenuAct::Quit
                | MenuAct::Help
                | MenuAct::About
                | MenuAct::ZoomIn
                | MenuAct::ZoomOut
                | MenuAct::ZoomReset
        );
        if needs_power && !self.power_on {
            return;
        }
        match a {
            MenuAct::OpenFolder => self.open_folder_dialog(),
            MenuAct::OpenFiles => self.open_files_dialog(),
            MenuAct::OpenCd => self.open_cd(),
            MenuAct::Eject => self.eject(),
            MenuAct::Quit => self.quit_app(),
            MenuAct::PlayPause => self.play_pause(),
            MenuAct::Stop => self.stop(),
            MenuAct::Prev => self.prev_track(false),
            MenuAct::Next => self.next_track(),
            MenuAct::Repeat => self.cycle_repeat(),
            MenuAct::Shuffle => self.set_shuffle(!self.shuffle),
            MenuAct::KeyLock => self.toggle_stretch(),
            MenuAct::TimeMode => self.toggle_time_mode(),
            MenuAct::TempoReset => {
                self.set_varispeed(100, true);
                self.flash("VAri  100", 0.6);
            }
            MenuAct::Power => self.toggle_power(),
            MenuAct::ZoomIn => self.set_zoom(self.current_zoom() * 1.1),
            MenuAct::ZoomOut => self.set_zoom(self.current_zoom() / 1.1),
            MenuAct::ZoomReset => {
                if let Some(id) = self.core.main_window_id() {
                    self.task(window::monitor_size(id).map(|s| action::app(Message::Monitor(s))));
                }
            }
            MenuAct::Output => self.open_output_settings(),
            MenuAct::Help => self.show_context(Ctx::Help),
            MenuAct::About => self.show_context(Ctx::About),
        }
    }

    fn on_mpris(&mut self, c: Cmd) {
        match c {
            Cmd::Raise => {
                if let Some(id) = self.core.main_window_id() {
                    self.task(window::gain_focus(id));
                }
            }
            Cmd::Quit => self.quit_app(),
            Cmd::Next => self.next_track(),
            Cmd::Previous => self.prev_track(true),
            Cmd::Pause => self.pause(),
            Cmd::PlayPause => self.play_pause(),
            Cmd::Stop => self.stop(),
            Cmd::Play => self.play(),
            Cmd::Seek(us) => self.seek_relative(us as f64 * 1000.0),
            Cmd::SetPosition(tid, us) => {
                if tid == self.trackid() {
                    self.seek_to(us * 1000);
                }
            }
            Cmd::OpenUri(u) => self.open_any(&[u]),
            Cmd::Loop(r) => self.set_repeat(r),
            Cmd::Rate(r) => self.set_varispeed(pyround(r * 100.0) as i32, false),
            Cmd::Shuffle(s) => self.set_shuffle(s),
            Cmd::Volume(v) => self.set_level(pyround(v.clamp(0.0, 1.0) * 100.0) as i32),
        }
    }

    // ------------------------------------------------------------ Maus
    fn on_pointer(&mut self, p: Pointer) {
        match p.kind {
            PKind::Down(b) => self.on_begin(b, p.x, p.y, p.shift),
            PKind::Move => self.on_update(p.x, p.y, p.shift),
            PKind::Up => self.on_end(p.x, p.y),
            PKind::Scroll(step) => self.on_scroll(step, p.x, p.y),
        }
    }

    fn on_begin(&mut self, btn: Btn, x: f64, y: f64, shift: bool) {
        let rid = face::hit(x, y).map(str::to_string);
        let btn_n: u8 = match btn {
            Btn::Left => 1,
            Btn::Middle => 2,
            Btn::Right => 3,
        };
        let Some(rid) = rid else {
            if btn == Btn::Left {
                // freie Fläche: Fenster verschieben
                self.task(self.core.drag(None));
            }
            return;
        };
        if rid == "disc" && !self.power_on {
            if btn == Btn::Left {
                self.task(self.core.drag(None));
            }
            return;
        }
        if !self.power_on && rid != "power" {
            return;
        }
        self.act_seq += 1;
        let mut act = Act {
            seq: self.act_seq,
            id: rid.clone(),
            btn: btn_n,
            shift,
            x0: x,
            y0: y,
            long_at: None,
            long_done: false,
            moved: 0.0,
            start: 0,
            prev_angle: 0.0,
            was_playing: false,
            scrub: 0.0,
            last_seek: 0.0,
        };

        if rid == "varispeed" || rid == "level" {
            act.start = if rid == "varispeed" { self.varispeed } else { self.level };
            let t = now();
            if self.last_knob.0 == rid && t - self.last_knob.1 < 0.35 {
                if rid == "varispeed" {
                    self.set_varispeed(100, true);
                    self.flash("VAri  100", 0.6);
                }
                act.start = if rid == "varispeed" { self.varispeed } else { self.level };
            }
            self.last_knob = (rid.clone(), t);
            self.act = Some(act);
            return;
        }
        if rid == "jog" {
            self.jog_held = true;
            self.jog_acc = 0.0;
            self.pressed.insert("jog".into());
            self.act = Some(act);
            return;
        }
        if rid == "disc" {
            act.prev_angle = (y - DISC_C.1).atan2(x - DISC_C.0);
            act.was_playing = self.engine.state() == PlayState::Playing;
            act.scrub = self.engine.position() as f64;
            self.act = Some(act);
            return;
        }
        if rid == "main_display" {
            self.act = Some(act);
            return;
        }
        // Taste
        self.pressed.insert(rid.clone());
        let long = (btn_n == 1 && (rid == "power" || rid == "key_C" || rid == "key_T"))
            || (rid.starts_with("cue") && btn_n == 1 && !shift);
        if long {
            act.long_at = Some(now() + 0.65);
        }
        self.act = Some(act);
    }

    fn on_long(&mut self, rid: &str) {
        if rid == "power" {
            self.quit_app();
        } else if rid == "key_C" {
            self.keypad_long("C");
        } else if rid == "key_T" {
            self.keypad_long("T");
        } else if let Some(n) = rid.strip_prefix("cue") {
            self.cue_set(n.parse::<usize>().unwrap_or(1).saturating_sub(1).min(2));
        }
    }

    fn on_update(&mut self, x: f64, y: f64, shift: bool) {
        let Some(mut act) = self.act.take() else { return };
        let (ox, oy) = (x - act.x0, y - act.y0);
        act.moved = act.moved.max(ox.hypot(oy));
        if act.id == "varispeed" || act.id == "level" {
            let k = if shift { 0.2 } else { 1.0 };
            let delta = -oy + ox * 0.5;
            if act.id == "varispeed" {
                self.set_varispeed(pyround(act.start as f64 + delta * k * 100.0 / 180.0) as i32, false);
            } else {
                self.set_level(pyround(act.start as f64 + delta * k * 100.0 / 220.0) as i32);
            }
        } else if act.id == "jog" {
            self.jog = (ox / (JOG_TRAVEL * 1.6)).clamp(-1.0, 1.0);
        } else if act.id == "disc" {
            let ang = (y - DISC_C.1).atan2(x - DISC_C.0);
            let d = (ang - act.prev_angle + PI).rem_euclid(2.0 * PI) - PI;
            act.prev_angle = ang;
            if act.moved > 4.0 && !self.scrubbing {
                self.scrubbing = true;
                if act.was_playing {
                    self.engine.pause();
                }
            }
            if self.scrubbing {
                self.disc_angle += d;
                act.scrub = (act.scrub + d / (2.0 * PI) * SCRUB_NS_PER_TURN).max(0.0);
                let t = now();
                if t - act.last_seek > 0.06 {
                    act.last_seek = t;
                    self.seek_to(act.scrub as i64);
                }
            }
        }
        self.act = Some(act);
    }

    fn on_end(&mut self, x: f64, y: f64) {
        let Some(act) = self.act.take() else { return };
        let rid = act.id.clone();
        self.pressed.remove(&rid);
        let inside = face::hit(x, y) == Some(rid.as_str());
        if rid == "jog" {
            self.jog_held = false;
        } else if rid == "disc" {
            if self.scrubbing {
                self.seek_to(act.scrub as i64);
                self.scrubbing = false;
                if act.was_playing {
                    self.engine.play();
                }
            } else if act.moved < 4.0 {
                self.play_pause();
            }
        } else if rid == "varispeed" || rid == "level" {
            if rid == "varispeed" && self.vs_at.is_none() {
                self.apply_varispeed();
            }
        } else if rid == "main_display" {
            if inside {
                self.toggle_time_mode();
            }
        } else if inside && !act.long_done {
            self.activate_control(&rid, act.btn, act.shift);
        }
        let _ = act.seq;
    }

    fn activate_control(&mut self, rid: &str, btn: u8, shift: bool) {
        if rid == "power" {
            self.toggle_power();
            return;
        }
        if !self.power_on {
            return;
        }
        if let Some(k) = rid.strip_prefix("key_") {
            self.keypad(k);
        } else if let Some(n) = rid.strip_prefix("cue") {
            let i = n.parse::<usize>().unwrap_or(1).saturating_sub(1).min(2);
            if btn == 3 || shift {
                self.cue_clear(i);
            } else {
                self.cue_press(i);
            }
        } else {
            match rid {
                "enter" => self.enter(),
                "play" => self.play_pause(),
                "stop" => self.stop(),
                "prev" => self.prev_track(false),
                "next" => self.next_track(),
                "data" => {
                    if btn == 3 {
                        self.open_cd();
                    } else {
                        self.open_folder_dialog();
                    }
                }
                "usb" => self.open_files_dialog(),
                "cd" => self.open_cd(),
                "vs_display" => self.toggle_stretch(),
                "repeat" => self.cycle_repeat(),
                "shuffle" => self.set_shuffle(!self.shuffle),
                "eject" => self.eject(),
                "output" => self.open_output_settings(),
                "sync" => self.show_context(Ctx::Help),
                _ => {}
            }
        }
    }

    fn on_scroll(&mut self, step: f64, x: f64, y: f64) {
        if !self.power_on || step == 0.0 {
            return;
        }
        let or_one = |r: i64| {
            if r != 0 {
                r
            } else if step > 0.0 {
                1
            } else {
                -1
            }
        };
        match face::hit(x, y) {
            Some("varispeed") => self.set_varispeed(self.varispeed + or_one(pyround(step)) as i32, false),
            Some("disc") | Some("jog") => {
                if self.has_tracks() {
                    self.disc_angle += step * 0.15;
                    self.seek_relative(step * 2e9);
                }
            }
            _ => self.set_level(self.level + or_one(pyround(step * 2.0)) as i32),
        }
    }

    // ------------------------------------------------------------ Tastatur
    fn on_key(&mut self, key: Key, modified: Key, mods: Modifiers) {
        let ctrl = mods.control();
        let shift = mods.shift();
        let ch: Option<String> = match &key {
            Key::Character(c) => Some(c.to_lowercase()),
            _ => None,
        };
        let mch: Option<String> = match &modified {
            Key::Character(c) => Some(c.to_string()),
            _ => None,
        };
        let named = match &key {
            Key::Named(n) => Some(*n),
            _ => None,
        };
        let c = ch.as_deref().unwrap_or("");
        let m = mch.as_deref().unwrap_or("");

        if ctrl {
            match (c, m) {
                (_, "+") | ("+", _) | ("=", _) => self.set_zoom(self.current_zoom() * 1.1),
                ("-", _) => self.set_zoom(self.current_zoom() / 1.1),
                ("0", _) => self.on_menu(MenuAct::ZoomReset),
                ("o", _) => {
                    if self.power_on {
                        self.open_files_dialog();
                    }
                }
                ("q", _) => self.quit_app(),
                _ => {}
            }
            return;
        }
        if named == Some(Named::F1) {
            self.show_context(Ctx::Help);
            return;
        }
        if !self.power_on && c != "p" {
            return;
        }
        if c.len() == 1 && c.chars().all(|x| x.is_ascii_digit()) {
            self.flash_key(&format!("key_{c}"));
            self.keypad(c);
            return;
        }
        if let Some(n) = named {
            match n {
                Named::Enter => {
                    self.flash_key("enter");
                    self.enter();
                }
                Named::Escape => {
                    self.flash_key("stop");
                    self.stop();
                }
                Named::PageDown => {
                    self.flash_key("next");
                    self.next_track();
                }
                Named::PageUp => {
                    self.flash_key("prev");
                    self.prev_track(false);
                }
                Named::ArrowRight => self.seek_relative(if shift { 30.0 } else { 5.0 } * 1e9),
                Named::ArrowLeft => self.seek_relative(-(if shift { 30.0 } else { 5.0 }) * 1e9),
                Named::ArrowUp => self.set_level(self.level + 2),
                Named::ArrowDown => self.set_level(self.level - 2),
                Named::Backspace | Named::Delete => {
                    self.flash_key("key_C");
                    self.entry.clear();
                }
                Named::F2 | Named::F3 | Named::F4 => {
                    let i = match n {
                        Named::F2 => 0,
                        Named::F3 => 1,
                        _ => 2,
                    };
                    self.mem_key(i, shift);
                }
                _ => {}
            }
            return;
        }
        match (c, m) {
            (" ", _) => {
                self.flash_key("play");
                self.play_pause();
            }
            ("n", _) => {
                self.flash_key("next");
                self.next_track();
            }
            ("b", _) => {
                self.flash_key("prev");
                self.prev_track(false);
            }
            (".", _) => {
                self.flash_key("stop");
                self.stop();
            }
            (_, "+") | ("]", _) => self.set_varispeed(self.varispeed + 1, false),
            ("-", _) | ("[", _) => self.set_varispeed(self.varispeed - 1, false),
            (_, "#") | ("#", _) | ("\\", _) => {
                self.set_varispeed(100, true);
                self.flash("VAri  100", 0.6);
            }
            ("t", _) => {
                self.flash_key("key_T");
                self.toggle_time_mode();
            }
            ("c", _) => {
                self.flash_key("key_C");
                self.entry.clear();
            }
            ("m", _) => self.toggle_stretch(),
            ("r", _) => self.cycle_repeat(),
            ("s", _) => self.set_shuffle(!self.shuffle),
            ("q", _) => self.mem_key(0, shift),
            ("w", _) => self.mem_key(1, shift),
            ("e", _) => self.mem_key(2, shift),
            ("o", _) => self.open_folder_dialog(),
            ("d", _) => self.open_cd(),
            ("j", _) => self.eject(),
            ("p", _) => {
                self.flash_key("power");
                self.toggle_power();
            }
            ("h", _) | (_, "?") => self.show_context(Ctx::Help),
            _ => {}
        }
    }

    fn mem_key(&mut self, i: usize, shift: bool) {
        self.flash_key(&format!("cue{}", i + 1));
        if shift {
            self.cue_set(i);
        } else {
            self.cue_press(i);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_sort() {
        let mut v = vec!["Track 10.mp3", "track 2.mp3", "Track 1.mp3"];
        v.sort_by_key(|s| natkey(s));
        assert_eq!(v, vec!["Track 1.mp3", "track 2.mp3", "Track 10.mp3"]);
    }

    #[test]
    fn uris() {
        let u = path_to_uri("/tmp/Mein Lied ä.flac");
        assert!(u.starts_with("file:///tmp/Mein%20Lied"));
        assert_eq!(uri_to_path(&u).as_deref(), Some("/tmp/Mein Lied ä.flac"));
        assert_eq!(unescape("a%20b%C3%A4"), "a bä");
    }

    #[test]
    fn uri_list() {
        let l = UriList::try_from((b"# c\r\nfile:///a/b.mp3\r\nfile:///c%20d\r\n".to_vec(), "text/uri-list".into()))
            .unwrap();
        assert_eq!(l.0, vec!["file:///a/b.mp3", "file:///c%20d"]);
    }
}
