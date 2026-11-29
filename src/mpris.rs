//! MPRIS2-Schnittstelle: COSMIC-Mediensteuerung (Panel), Medientasten, Sperrbildschirm.
//!
//! Der D-Bus-Server läuft als iced-Subscription. Die App schreibt ihren Zustand in
//! einen gemeinsamen Schnappschuss und meldet Änderungen über einen Kanal; Befehle
//! von außen (Play, Next, Lautstärke …) kommen als Nachrichten zurück in die App.

use cosmic::iced::futures::{self, SinkExt, Stream};
use cosmic::iced::{stream, Subscription};
use mpris_server::zbus::{fdo, Result as ZResult};
use mpris_server::{
    LoopStatus, Metadata, PlaybackRate, PlaybackStatus, PlayerInterface, Property, RootInterface, Server, Signal,
    Time, TrackId, Volume,
};
use std::any::TypeId;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

use crate::app::{Message, APP_ID, APP_NAME};

const BUS_SUFFIX: &str = "thisismade_cdp2_cosmic";

const MIME: &[&str] = &[
    "audio/mpeg", "audio/flac", "audio/x-flac", "audio/ogg", "audio/x-vorbis+ogg", "audio/opus", "audio/x-wav",
    "audio/wav", "audio/aac", "audio/mp4", "audio/x-m4a", "audio/x-aiff", "audio/x-ms-wma", "audio/x-ape",
    "audio/x-wavpack", "audio/x-matroska", "audio/x-mpegurl", "x-content/audio-cdda",
];

/// Befehle von der Mediensteuerung an die App
#[derive(Clone, Debug)]
pub enum Cmd {
    Raise,
    Quit,
    Next,
    Previous,
    Pause,
    PlayPause,
    Stop,
    Play,
    /// relativ, Mikrosekunden
    Seek(i64),
    /// (TrackId, Mikrosekunden)
    SetPosition(String, i64),
    OpenUri(String),
    /// 0 aus, 1 alle, 2 einer
    Loop(i32),
    Rate(f64),
    Shuffle(bool),
    Volume(f64),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MetaSnap {
    pub trackid: String,
    pub length_us: i64,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub url: Option<String>,
    pub track_number: Option<i32>,
    pub art_url: Option<String>,
}

/// Zustand, den die Mediensteuerung abfragen kann
#[derive(Clone, Debug, PartialEq)]
pub struct Snap {
    /// 0 gestoppt, 1 spielt, 2 Pause
    pub status: u8,
    pub repeat: i32,
    pub rate: f64,
    pub shuffle: bool,
    pub volume: f64,
    pub position_us: i64,
    pub has_tracks: bool,
    pub min_rate: f64,
    pub max_rate: f64,
    pub meta: MetaSnap,
}

impl Default for Snap {
    fn default() -> Self {
        Snap {
            status: 0,
            repeat: 0,
            rate: 1.0,
            shuffle: false,
            volume: 0.8,
            position_us: 0,
            has_tracks: false,
            min_rate: 0.5,
            max_rate: 1.5,
            meta: MetaSnap { trackid: "/io/github/thisismade/cdp2cosmic/track/0".into(), ..Default::default() },
        }
    }
}

impl Snap {
    fn playback_status(&self) -> PlaybackStatus {
        match self.status {
            1 => PlaybackStatus::Playing,
            2 => PlaybackStatus::Paused,
            _ => PlaybackStatus::Stopped,
        }
    }

    fn loop_status(&self) -> LoopStatus {
        match self.repeat {
            1 => LoopStatus::Playlist,
            2 => LoopStatus::Track,
            _ => LoopStatus::None,
        }
    }

    fn metadata(&self) -> Metadata {
        let m = &self.meta;
        let tid = TrackId::try_from(m.trackid.clone())
            .or_else(|_| TrackId::try_from("/io/github/thisismade/cdp2cosmic/track/0"))
            .ok();
        let mut b = Metadata::builder();
        if let Some(t) = tid {
            b = b.trackid(t);
        }
        if !self.has_tracks {
            return b.build();
        }
        if m.length_us > 0 {
            b = b.length(Time::from_micros(m.length_us));
        }
        if !m.title.is_empty() {
            b = b.title(m.title.clone());
        }
        if let Some(a) = m.artist.as_ref().filter(|s| !s.is_empty()) {
            b = b.artist([a.clone()]);
        }
        if let Some(a) = m.album.as_ref().filter(|s| !s.is_empty()) {
            b = b.album(a.clone());
        }
        if let Some(u) = m.url.as_ref().filter(|s| !s.is_empty()) {
            b = b.url(u.clone());
        }
        if let Some(n) = m.track_number.filter(|n| *n > 0) {
            b = b.track_number(n);
        }
        if let Some(u) = m.art_url.as_ref() {
            b = b.art_url(u.clone());
        }
        b.build()
    }
}

/// Meldungen der App an den Server
#[derive(Debug)]
pub enum Note {
    /// Schnappschuss hat sich geändert → PropertiesChanged senden
    Changed,
    /// Position wurde gesprungen (Mikrosekunden)
    Seeked(i64),
}

/// Verbindung der App zum laufenden Server
#[derive(Clone, Debug)]
pub struct Handle {
    pub snap: Arc<Mutex<Snap>>,
    pub tx: mpsc::UnboundedSender<Note>,
}

impl Handle {
    /// Schreibt den neuen Zustand; meldet nur echte Änderungen
    /// (die Position allein löst kein Signal aus).
    pub fn update(&self, new: Snap) {
        let changed = match self.snap.lock() {
            Ok(mut s) => {
                let mut a = s.clone();
                a.position_us = new.position_us;
                let ch = a != new;
                *s = new;
                ch
            }
            Err(_) => false,
        };
        if changed {
            let _ = self.tx.send(Note::Changed);
        }
    }

    pub fn seeked(&self, us: i64) {
        let _ = self.tx.send(Note::Seeked(us));
    }
}

#[derive(Clone, Debug)]
pub enum MprisMsg {
    Ready(Handle),
    Cmd(Cmd),
}

struct Player {
    out: tokio::sync::Mutex<futures::channel::mpsc::Sender<Message>>,
    snap: Arc<Mutex<Snap>>,
}

impl Player {
    async fn cmd(&self, c: Cmd) -> fdo::Result<()> {
        self.out
            .lock()
            .await
            .send(Message::Mpris(MprisMsg::Cmd(c)))
            .await
            .map_err(|e| fdo::Error::Failed(e.to_string()))
    }

    fn get(&self) -> Snap {
        self.snap.lock().map(|s| s.clone()).unwrap_or_default()
    }
}

impl RootInterface for Player {
    async fn raise(&self) -> fdo::Result<()> {
        self.cmd(Cmd::Raise).await
    }
    async fn quit(&self) -> fdo::Result<()> {
        self.cmd(Cmd::Quit).await
    }
    async fn can_quit(&self) -> fdo::Result<bool> {
        Ok(true)
    }
    async fn fullscreen(&self) -> fdo::Result<bool> {
        Ok(false)
    }
    async fn set_fullscreen(&self, _fullscreen: bool) -> ZResult<()> {
        Ok(())
    }
    async fn can_set_fullscreen(&self) -> fdo::Result<bool> {
        Ok(false)
    }
    async fn can_raise(&self) -> fdo::Result<bool> {
        Ok(true)
    }
    async fn has_track_list(&self) -> fdo::Result<bool> {
        Ok(false)
    }
    async fn identity(&self) -> fdo::Result<String> {
        Ok(APP_NAME.to_string())
    }
    async fn desktop_entry(&self) -> fdo::Result<String> {
        Ok(APP_ID.to_string())
    }
    async fn supported_uri_schemes(&self) -> fdo::Result<Vec<String>> {
        Ok(vec!["file".into(), "cdda".into()])
    }
    async fn supported_mime_types(&self) -> fdo::Result<Vec<String>> {
        Ok(MIME.iter().map(|s| s.to_string()).collect())
    }
}

impl PlayerInterface for Player {
    async fn next(&self) -> fdo::Result<()> {
        self.cmd(Cmd::Next).await
    }
    async fn previous(&self) -> fdo::Result<()> {
        self.cmd(Cmd::Previous).await
    }
    async fn pause(&self) -> fdo::Result<()> {
        self.cmd(Cmd::Pause).await
    }
    async fn play_pause(&self) -> fdo::Result<()> {
        self.cmd(Cmd::PlayPause).await
    }
    async fn stop(&self) -> fdo::Result<()> {
        self.cmd(Cmd::Stop).await
    }
    async fn play(&self) -> fdo::Result<()> {
        self.cmd(Cmd::Play).await
    }
    async fn seek(&self, offset: Time) -> fdo::Result<()> {
        self.cmd(Cmd::Seek(offset.as_micros())).await
    }
    async fn set_position(&self, track_id: TrackId, position: Time) -> fdo::Result<()> {
        let tid = track_id.into_inner().as_str().to_owned();
        self.cmd(Cmd::SetPosition(tid, position.as_micros())).await
    }
    async fn open_uri(&self, uri: String) -> fdo::Result<()> {
        self.cmd(Cmd::OpenUri(uri)).await
    }
    async fn playback_status(&self) -> fdo::Result<PlaybackStatus> {
        Ok(self.get().playback_status())
    }
    async fn loop_status(&self) -> fdo::Result<LoopStatus> {
        Ok(self.get().loop_status())
    }
    async fn set_loop_status(&self, loop_status: LoopStatus) -> ZResult<()> {
        let r = match loop_status {
            LoopStatus::None => 0,
            LoopStatus::Playlist => 1,
            LoopStatus::Track => 2,
        };
        let _ = self.cmd(Cmd::Loop(r)).await;
        Ok(())
    }
    async fn rate(&self) -> fdo::Result<PlaybackRate> {
        Ok(self.get().rate)
    }
    async fn set_rate(&self, rate: PlaybackRate) -> ZResult<()> {
        if rate > 0.0 {
            let _ = self.cmd(Cmd::Rate(rate)).await;
        }
        Ok(())
    }
    async fn shuffle(&self) -> fdo::Result<bool> {
        Ok(self.get().shuffle)
    }
    async fn set_shuffle(&self, shuffle: bool) -> ZResult<()> {
        let _ = self.cmd(Cmd::Shuffle(shuffle)).await;
        Ok(())
    }
    async fn metadata(&self) -> fdo::Result<Metadata> {
        Ok(self.get().metadata())
    }
    async fn volume(&self) -> fdo::Result<Volume> {
        Ok(self.get().volume)
    }
    async fn set_volume(&self, volume: Volume) -> ZResult<()> {
        let _ = self.cmd(Cmd::Volume(volume)).await;
        Ok(())
    }
    async fn position(&self) -> fdo::Result<Time> {
        Ok(Time::from_micros(self.get().position_us))
    }
    async fn minimum_rate(&self) -> fdo::Result<PlaybackRate> {
        Ok(self.get().min_rate)
    }
    async fn maximum_rate(&self) -> fdo::Result<PlaybackRate> {
        Ok(self.get().max_rate)
    }
    async fn can_go_next(&self) -> fdo::Result<bool> {
        Ok(self.get().has_tracks)
    }
    async fn can_go_previous(&self) -> fdo::Result<bool> {
        Ok(self.get().has_tracks)
    }
    async fn can_play(&self) -> fdo::Result<bool> {
        Ok(self.get().has_tracks)
    }
    async fn can_pause(&self) -> fdo::Result<bool> {
        Ok(self.get().has_tracks)
    }
    async fn can_seek(&self) -> fdo::Result<bool> {
        Ok(self.get().has_tracks)
    }
    async fn can_control(&self) -> fdo::Result<bool> {
        Ok(true)
    }
}

fn props_diff(old: &Snap, new: &Snap) -> Vec<Property> {
    let mut p = Vec::new();
    if old.status != new.status {
        p.push(Property::PlaybackStatus(new.playback_status()));
    }
    if old.repeat != new.repeat {
        p.push(Property::LoopStatus(new.loop_status()));
    }
    if old.rate != new.rate {
        p.push(Property::Rate(new.rate));
    }
    if old.shuffle != new.shuffle {
        p.push(Property::Shuffle(new.shuffle));
    }
    if old.volume != new.volume {
        p.push(Property::Volume(new.volume));
    }
    if old.meta != new.meta || old.has_tracks != new.has_tracks {
        p.push(Property::Metadata(new.metadata()));
    }
    if old.has_tracks != new.has_tracks {
        let h = new.has_tracks;
        p.push(Property::CanGoNext(h));
        p.push(Property::CanGoPrevious(h));
        p.push(Property::CanPlay(h));
        p.push(Property::CanPause(h));
        p.push(Property::CanSeek(h));
    }
    p
}

fn server_stream() -> impl Stream<Item = Message> {
    stream::channel(16, move |mut out: futures::channel::mpsc::Sender<Message>| async move {
        let (tx, mut rx) = mpsc::unbounded_channel::<Note>();
        let snap = Arc::new(Mutex::new(Snap::default()));
        let player = Player { out: tokio::sync::Mutex::new(out.clone()), snap: snap.clone() };
        match Server::new(BUS_SUFFIX, player).await {
            Ok(server) => {
                let _ = out.send(Message::Mpris(MprisMsg::Ready(Handle { snap: snap.clone(), tx }))).await;
                let mut last = snap.lock().map(|s| s.clone()).unwrap_or_default();
                while let Some(note) = rx.recv().await {
                    match note {
                        Note::Changed => {
                            let cur = snap.lock().map(|s| s.clone()).unwrap_or_default();
                            let props = props_diff(&last, &cur);
                            last = cur;
                            if !props.is_empty() {
                                let _ = server.properties_changed(props).await;
                            }
                        }
                        Note::Seeked(us) => {
                            let _ = server.emit(Signal::Seeked { position: Time::from_micros(us) }).await;
                        }
                    }
                }
                std::future::pending::<()>().await;
            }
            Err(e) => {
                eprintln!("MPRIS nicht verfügbar: {e}");
                std::future::pending::<()>().await;
            }
        }
    })
}

pub fn subscription() -> Subscription<Message> {
    struct MprisSubscription;
    Subscription::run_with(TypeId::of::<MprisSubscription>(), |_| server_stream())
}
