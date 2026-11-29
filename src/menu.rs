//! COSMIC-Menüleiste in der Kopfzeile und Hilfe-/Info-Texte.

use crate::app::Message;
use cosmic::iced::keyboard::key::Named;
use cosmic::iced::keyboard::Key;
use cosmic::widget::menu::key_bind::{KeyBind, Modifier};
use cosmic::widget::menu::{self, ItemHeight, ItemWidth, MenuBar};
use cosmic::widget::RcElementWrapper;
use cosmic::{theme, Element};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MenuAct {
    OpenFolder,
    OpenFiles,
    OpenCd,
    Eject,
    Quit,
    PlayPause,
    Stop,
    Prev,
    Next,
    Repeat,
    Shuffle,
    KeyLock,
    TimeMode,
    TempoReset,
    Power,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Output,
    Help,
    About,
}

impl menu::Action for MenuAct {
    type Message = Message;

    fn message(&self) -> Message {
        Message::Menu(*self)
    }
}

/// Tastenkürzel – nur zur Anzeige im Menü; ausgewertet werden sie in `App::on_key`.
pub fn key_binds() -> HashMap<KeyBind, MenuAct> {
    let mut kb = HashMap::new();
    let mut bind = |mods: Vec<Modifier>, key: Key, act: MenuAct| {
        kb.insert(KeyBind { modifiers: mods, key }, act);
    };
    let ch = |c: &str| Key::Character(c.into());
    bind(vec![], ch("o"), MenuAct::OpenFolder);
    bind(vec![Modifier::Ctrl], ch("o"), MenuAct::OpenFiles);
    bind(vec![], ch("d"), MenuAct::OpenCd);
    bind(vec![], ch("j"), MenuAct::Eject);
    bind(vec![Modifier::Ctrl], ch("q"), MenuAct::Quit);
    bind(vec![], Key::Named(Named::Space), MenuAct::PlayPause);
    bind(vec![], Key::Named(Named::Escape), MenuAct::Stop);
    bind(vec![], ch("b"), MenuAct::Prev);
    bind(vec![], ch("n"), MenuAct::Next);
    bind(vec![], ch("r"), MenuAct::Repeat);
    bind(vec![], ch("s"), MenuAct::Shuffle);
    bind(vec![], ch("m"), MenuAct::KeyLock);
    bind(vec![], ch("t"), MenuAct::TimeMode);
    bind(vec![], ch("#"), MenuAct::TempoReset);
    bind(vec![], ch("p"), MenuAct::Power);
    bind(vec![Modifier::Ctrl], ch("+"), MenuAct::ZoomIn);
    bind(vec![Modifier::Ctrl], ch("-"), MenuAct::ZoomOut);
    bind(vec![Modifier::Ctrl], ch("0"), MenuAct::ZoomReset);
    bind(vec![], Key::Named(Named::F1), MenuAct::Help);
    kb
}

pub struct MenuState {
    pub repeat: i32,
    pub shuffle: bool,
    pub stretch: bool,
    pub power_on: bool,
}

fn root(label: &'static str) -> RcElementWrapper<Message> {
    RcElementWrapper::new(Element::from(menu::root(label)))
}

pub fn menu_bar<'a>(kb: &HashMap<KeyBind, MenuAct>, st: MenuState) -> Element<'a, Message> {
    use menu::Item;
    let repeat_label = match st.repeat {
        1 => "Wiederholen: alle",
        2 => "Wiederholen: einen Titel",
        _ => "Wiederholen: aus",
    };
    MenuBar::new(vec![
        menu::Tree::with_children(
            root("Datei"),
            menu::items(
                kb,
                vec![
                    Item::Button("Ordner laden …", None, MenuAct::OpenFolder),
                    Item::Button("Dateien laden …", None, MenuAct::OpenFiles),
                    Item::Button("Audio-CD lesen", None, MenuAct::OpenCd),
                    Item::Divider,
                    Item::Button("Auswerfen", None, MenuAct::Eject),
                    Item::Divider,
                    Item::Button("Beenden", None, MenuAct::Quit),
                ],
            ),
        ),
        menu::Tree::with_children(
            root("Wiedergabe"),
            menu::items(
                kb,
                vec![
                    Item::Button("Wiedergabe / Pause", None, MenuAct::PlayPause),
                    Item::Button("Stopp", None, MenuAct::Stop),
                    Item::Button("Vorheriger Titel", None, MenuAct::Prev),
                    Item::Button("Nächster Titel", None, MenuAct::Next),
                    Item::Divider,
                    Item::CheckBox(repeat_label, None, st.repeat > 0, MenuAct::Repeat),
                    Item::CheckBox("Zufall", None, st.shuffle, MenuAct::Shuffle),
                    Item::CheckBox("Key Lock (Time Stretch)", None, st.stretch, MenuAct::KeyLock),
                    Item::Button("Tempo 100 %", None, MenuAct::TempoReset),
                    Item::Divider,
                    Item::Button("Ausgabegerät (COSMIC-Einstellungen) …", None, MenuAct::Output),
                ],
            ),
        ),
        menu::Tree::with_children(
            root("Ansicht"),
            menu::items(
                kb,
                vec![
                    Item::Button("Restzeit / vergangene Zeit", None, MenuAct::TimeMode),
                    Item::CheckBox("Eingeschaltet (Power)", None, st.power_on, MenuAct::Power),
                    Item::Divider,
                    Item::Button("Größer", None, MenuAct::ZoomIn),
                    Item::Button("Kleiner", None, MenuAct::ZoomOut),
                    Item::Button("Passend zum Bildschirm", None, MenuAct::ZoomReset),
                ],
            ),
        ),
        menu::Tree::with_children(
            root("Hilfe"),
            menu::items(
                kb,
                vec![
                    Item::Button("Bedienung", None, MenuAct::Help),
                    Item::Button("Über thisismade CDP-2 COSMIC", None, MenuAct::About),
                ],
            ),
        ),
    ])
    .item_height(ItemHeight::Dynamic(40))
    .item_width(ItemWidth::Uniform(320))
    .spacing(theme::active().cosmic().spacing.space_xxxs.into())
    .into()
}

/// Bedienungsanleitung: (Überschrift, Zeilen)
pub const HELP: &[(&str, &[&str])] = &[
    (
        "Laden",
        &[
            "OPEN: Ordner laden (Unterordner werden mitgelesen)",
            "FILES: einzelne Dateien oder Playlists (.m3u) laden",
            "CD: Audio-CD aus dem Laufwerk lesen",
            "Dateien oder Ordner einfach auf den Player ziehen",
            "EJECT: Disc auswerfen",
        ],
    ),
    (
        "Laufwerk",
        &[
            "▶❚❚ Play/Pause · ■ Stopp · ⏮ ⏭ Titel zurück/vor (⏮ nach mehr als 3 s: zurück zum Titelanfang)",
            "Klick auf die Disc: Play/Pause · Disc mit der Maus drehen: scratchen/spulen",
            "Mausrad über der Disc: ±2 s",
        ],
    ),
    (
        "Ziffernblock",
        &[
            "Titelnummer tippen, dann ENTER → springt zum Titel",
            "TIME: vergangene Zeit ↔ Restzeit · gedrückt halten: Key Lock an/aus",
            "CLR: Eingabe löschen; ohne Eingabe: Wiederholen umschalten",
            "CLR gedrückt halten: Zufall an/aus",
        ],
    ),
    (
        "Memory A · B · C",
        &[
            "Leere Taste: Merkpunkt an der aktuellen Stelle setzen (LED leuchtet)",
            "Belegte Taste: dorthin springen und spielen",
            "Gedrückt halten: Merkpunkt neu setzen · Rechtsklick oder Shift+Klick: löschen",
            "Merkpunkte werden pro Titel gespeichert",
        ],
    ),
    (
        "Shuttle",
        &["Schieber nach links/rechts ziehen: Rück-/Vorlauf, je weiter, desto schneller (bis 16×)"],
    ),
    (
        "Tempo",
        &[
            "Fader ziehen (hoch = schneller) oder Mausrad, Shift = fein, Doppelklick = 100 %",
            "Bereich 50–150 %. KEY LOCK aus = Tempo und Tonhöhe ändern sich gemeinsam (Varispeed)",
            "KEY LOCK an = nur das Tempo ändert sich, die Tonhöhe bleibt (Time Stretch)",
        ],
    ),
    (
        "Volume und Modus",
        &["Drehregler ziehen oder Mausrad · REPEAT aus/alle/einer · SHUFFLE Zufall"],
    ),
    (
        "Display",
        &[
            "TRACK = aktueller Titel · TOTAL = Anzahl Titel · TIME = Minuten:Sekunden",
            "Rechts leuchten REPEAT, SHUFFLE, KEY LOCK, PAUSE und REMAIN (Restzeit)",
            "Klick aufs Display: Zeitmodus umschalten",
        ],
    ),
    (
        "Oben",
        &[
            "OUTPUT öffnet die COSMIC-Klangeinstellungen (Ausgabegerät) · HELP diese Hilfe",
            "POWER Standby, gedrückt halten = Beenden",
            "MPRIS-LED: mit der COSMIC-Mediensteuerung im Panel verbunden",
        ],
    ),
    (
        "Tastatur",
        &[
            "Leertaste Play/Pause · Esc Stopp · N/B oder Bild↓/Bild↑ Titel",
            "←/→ ±5 s (Shift ±30 s) · ↑/↓ Lautstärke · 0–9 + Enter Titelwahl",
            "+/- Tempo ±1 · # Tempo 100 · M Key Lock",
            "Q W E Memory A–C (Shift = setzen) · T Zeitmodus · R Wiederholen · S Zufall",
            "O Ordner · Strg+O Dateien · D Audio-CD · J Auswerfen · P Power",
            "Strg +/−/0 Größe · F1/H Hilfe · Strg+Q Beenden",
            "Fenster verschieben: Kopfzeile oder freie Fläche ziehen",
        ],
    ),
    (
        "COSMIC",
        &[
            "Medientasten, Sperrbildschirm und das Medien-Applet im Panel funktionieren über MPRIS.",
            "Während der Wiedergabe wird der Leerlauf (Bildschirmsperre, Ruhezustand) verhindert.",
        ],
    ),
];
