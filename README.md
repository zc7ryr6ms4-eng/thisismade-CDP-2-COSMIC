# thisismade CDP-2 COSMIC

![thisismade CDP-2 COSMIC](data/screenshot.png)

Der **thisismade CDP-2 als native COSMIC-App**: in Rust geschrieben, mit **libcosmic** auf dem Stand von
**COSMIC Epoch 1.12** (derselbe Commit wie der COSMIC-Player 1.12) und GStreamer für die Wiedergabe.

Ein CD-Deck für alle Musikdateien im alten Stil: drehende Disc zum Scratchen, rotes LED-Display mit
Pegelanzeige, Tempo-Fader mit Key Lock, drei Memory-Cues, Shuttle-Suchlauf und Ziffernblock für die
direkte Titelwahl, Wiederholen und Zufall.

## Was COSMIC-typisch ist

- **libcosmic-Fenster** mit COSMIC-Kopfzeile, Fensterknöpfen und **Menüleiste** (Datei, Wiedergabe, Ansicht, Hilfe)
- **COSMIC-Theme**: Hell/Dunkel und Akzentfarbe folgen den Systemeinstellungen; die Gerätefront bleibt im thisismade-Design
- **Bedienung** und **Über** als COSMIC-Seitenleiste (Context Drawer)
- **Dateidialoge über das XDG-Portal** (COSMIC Files-Dialog)
- **Medien-Applet im Panel**, Medientasten und Sperrbildschirm über **MPRIS**
- **Leerlauf verhindern** während der Wiedergabe über das XDG-Inhibit-Portal (wie beim COSMIC-Player)
- **OUTPUT** öffnet die COSMIC-Klangeinstellungen (`cosmic-settings sound`)
- Läuft nativ unter **Wayland** (und unter X11)

## Installieren

Unter [**Releases**](../../releases/latest) liegt das fertige Paket für **Pop!_OS 24.04 (COSMIC)** sowie
Ubuntu 24.04 und neuer:

| Paket | So installierst du es |
|---|---|
| `thisismade-cdp-2-cosmic_*_amd64.deb` | doppelt anklicken (COSMIC Store) oder `sudo apt install ./thisismade-cdp-2-cosmic_*_amd64.deb` |

Oder mit einem Befehl:

```bash
wget -qO- https://raw.githubusercontent.com/zc7ryr6ms4-eng/thisismade-CDP-2-COSMIC/main/install.sh | bash
```

Danach: **thisismade CDP-2 COSMIC** im App-Starter (Super-Taste), oder `thisismade-cdp-2-cosmic ~/Musik` im Terminal.
Entfernen: `sudo apt remove thisismade-cdp-2-cosmic`.

Beim ersten Start werden Einstellungen, Memory-Cues und die letzte Playlist von **cdp-2** bzw. **CDP-2r** übernommen.
Alle drei Fassungen lassen sich nebeneinander installieren.

## Funktionen

- **Laden:** OPEN (Ordner inkl. Unterordner), FILES (Dateien, .m3u-Playlists), CD (Audio-CD), Drag & Drop
- **Laufwerk:** Play/Pause, Stop, Titel vor/zurück, Klick auf die Disc = Play/Pause, Disc drehen = scratchen
- **Tempo:** 50–150 %; **Key Lock** aus = Tempo + Tonhöhe (Varispeed), an = nur Tempo (Time Stretch)
- **Memory A/B/C:** Merkpunkte setzen, anspringen, löschen – pro Titel gespeichert
- **Shuttle:** Rück-/Vorlauf bis 16-fach
- **Ziffernblock:** Titelnummer + ENTER, TIME (Restzeit), CLR
- **Display:** Titel (Laufschrift), Anzahl, Zeit, Tempo, Lautstärke, Pegel L/R, Statusanzeigen
- Lückenlose Wiedergabe, Cover-Art auf der Disc, setzt beim nächsten Start an der letzten Stelle fort

Alle Tastenkürzel: im Player **F1**, **HELP** oder Menü *Hilfe → Bedienung*.

Formate: alles, was GStreamer abspielt – MP3, FLAC, OGG, Opus, WAV, AIFF, M4A/AAC, WMA, APE, WavPack u. a.
Für Key Lock in bester Qualität: `gstreamer1.0-plugins-bad` (soundtouch); für Audio-CDs: `gstreamer1.0-cdparanoia`.

## Aus dem Quellcode

```bash
sudo apt install cargo clang pkg-config libxkbcommon-dev libwayland-dev \
     libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev \
     gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-libav
cargo run --release -- ~/Musik     # direkt starten
bash build-deb.sh                  # .deb nach dist/ bauen
```

Benötigt ein aktuelles Rust (stable). Jeder Push wird auf GitHub Actions gebaut und unter **Wayland (Weston)**
und **X11** mit echtem GStreamer getestet (Abspielen, Pegel, Tempo, Cue, Screenshot); ein Tag `v*` baut das
.deb und veröffentlicht ein Release.

## Projektaufbau

| Datei | Inhalt |
|---|---|
| `src/app.rs` | COSMIC-Anwendung (libcosmic), Bedienlogik, Maus, Tastatur, Selbsttest |
| `src/design.rs` | Gerätefront: Zeichnen auf dem libcosmic-Canvas |
| `src/face.rs` | Layout, Klickflächen, 7-Segment-Tabelle |
| `src/paint.rs` | Zeichen-Helfer (Skalierung, Text, Drehung, Ausschnitt) |
| `src/engine.rs` | Audio-Engine (GStreamer playbin, Varispeed, Time Stretch, Pegel, lückenlos) |
| `src/mpris.rs` | MPRIS-Server für das COSMIC-Medien-Applet |
| `src/menu.rs` | Menüleiste, Tastenkürzel, Bedienungsanleitung |
| `build-deb.sh`, `install.sh` | Paket und Ein-Befehl-Installer |

## Andere Fassungen

- [thisismade-CDP-2](https://github.com/zc7ryr6ms4-eng/thisismade-CDP-2) – Python, GTK4 (GNOME)
- [thisismade-CDP-2r](https://github.com/zc7ryr6ms4-eng/thisismade-CDP-2r) – Rust, GTK4 (GNOME)

Lizenz: BSD 3-Clause (siehe LICENSE)
