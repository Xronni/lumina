use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

use zbus::blocking::Connection;
use zbus::interface;
use zbus::zvariant::{ObjectPath, Value};

#[derive(Debug, Clone)]
pub enum MprisCommand {
    Play,
    Pause,
    PlayPause,
    Stop,
    Next,
    Previous,
    Seek(f64),
    SetPosition(f64),
    SetVolume(f64),
}

#[derive(Debug, Clone)]
pub struct MprisSnapshot {
    pub playing: bool,
    pub idle: bool,
    pub title: String,
    pub url: String,
    pub duration_secs: f64,
    pub position_secs: f64,
    pub volume: f64,
}

impl Default for MprisSnapshot {
    fn default() -> Self {
        Self {
            playing: false,
            idle: true,
            title: String::new(),
            url: String::new(),
            duration_secs: 0.0,
            position_secs: 0.0,
            volume: 1.0,
        }
    }
}

struct MprisRoot;

#[interface(name = "org.mpris.MediaPlayer2")]
impl MprisRoot {
    fn raise(&self) {}
    fn quit(&self) {}

    #[zbus(property)]
    fn can_quit(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn can_raise(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn has_track_list(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn identity(&self) -> &'static str {
        "Lumina"
    }

    #[zbus(property)]
    fn desktop_entry(&self) -> &'static str {
        "lumina"
    }

    #[zbus(property)]
    fn supported_uri_schemes(&self) -> Vec<String> {
        vec!["http".into(), "https".into(), "file".into()]
    }

    #[zbus(property)]
    fn supported_mime_types(&self) -> Vec<String> {
        vec![
            "video/mp4".into(),
            "video/x-matroska".into(),
            "video/webm".into(),
        ]
    }
}

struct MprisPlayer {
    state: Arc<Mutex<MprisSnapshot>>,
    tx: Sender<MprisCommand>,
}

#[interface(name = "org.mpris.MediaPlayer2.Player")]
impl MprisPlayer {
    fn next(&self) {
        let _ = self.tx.send(MprisCommand::Next);
    }

    fn previous(&self) {
        let _ = self.tx.send(MprisCommand::Previous);
    }

    fn pause(&self) {
        let _ = self.tx.send(MprisCommand::Pause);
    }

    fn play_pause(&self) {
        let _ = self.tx.send(MprisCommand::PlayPause);
    }

    fn stop(&self) {
        let _ = self.tx.send(MprisCommand::Stop);
    }

    fn play(&self) {
        let _ = self.tx.send(MprisCommand::Play);
    }

    fn seek(&self, offset_us: i64) {
        let _ = self
            .tx
            .send(MprisCommand::Seek(offset_us as f64 / 1_000_000.0));
    }

    fn set_position(&self, _track_id: ObjectPath<'_>, position_us: i64) {
        let _ = self
            .tx
            .send(MprisCommand::SetPosition(position_us as f64 / 1_000_000.0));
    }

    #[zbus(property)]
    fn playback_status(&self) -> String {
        let s = self.state.lock().unwrap();
        if s.idle {
            "Stopped".into()
        } else if s.playing {
            "Playing".into()
        } else {
            "Paused".into()
        }
    }

    #[zbus(property)]
    fn rate(&self) -> f64 {
        1.0
    }

    #[zbus(property)]
    fn metadata(&self) -> HashMap<String, Value<'static>> {
        let s = self.state.lock().unwrap();
        let mut map: HashMap<String, Value<'static>> = HashMap::new();
        if let Ok(path) = ObjectPath::try_from("/org/lumina/track/current") {
            map.insert("mpris:trackid".into(), Value::from(path));
        }
        let title = if s.title.is_empty() {
            "Lumina".to_string()
        } else {
            s.title.clone()
        };
        map.insert("xesam:title".into(), Value::from(title));
        if !s.url.is_empty() {
            map.insert("xesam:url".into(), Value::from(s.url.clone()));
        }
        if s.duration_secs > 0.0 {
            let len_us = (s.duration_secs * 1_000_000.0) as i64;
            map.insert("mpris:length".into(), Value::from(len_us));
        }
        map
    }

    #[zbus(property)]
    fn volume(&self) -> f64 {
        self.state.lock().unwrap().volume
    }

    #[zbus(property)]
    fn set_volume(&self, v: f64) {
        let _ = self.tx.send(MprisCommand::SetVolume(v.clamp(0.0, 1.5)));
    }

    #[zbus(property)]
    fn position(&self) -> i64 {
        let s = self.state.lock().unwrap();
        (s.position_secs * 1_000_000.0) as i64
    }

    #[zbus(property)]
    fn minimum_rate(&self) -> f64 {
        0.25
    }

    #[zbus(property)]
    fn maximum_rate(&self) -> f64 {
        3.0
    }

    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_play(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_pause(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_seek(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_control(&self) -> bool {
        true
    }
}

/// Background MPRIS2 D-Bus controller exposing `org.mpris.MediaPlayer2.lumina`.
pub struct MprisController {
    state: Arc<Mutex<MprisSnapshot>>,
    rx: Receiver<MprisCommand>,
    notify_tx: Sender<()>,
    last_status_key: (bool, bool, String),
}

impl MprisController {
    pub fn start() -> Self {
        let state = Arc::new(Mutex::new(MprisSnapshot::default()));
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (notify_tx, notify_rx) = mpsc::channel();

        let state_bg = Arc::clone(&state);
        thread::spawn(move || {
            let conn = match Connection::session() {
                Ok(c) => c,
                Err(_) => return,
            };

            let root = MprisRoot;
            let player = MprisPlayer {
                state: Arc::clone(&state_bg),
                tx: cmd_tx,
            };

            let path = "/org/mpris/MediaPlayer2";
            if conn.object_server().at(path, root).is_err() {
                return;
            }
            if conn.object_server().at(path, player).is_err() {
                return;
            }

            let bus_name = "org.mpris.MediaPlayer2.lumina";
            if conn.request_name(bus_name).is_err() {
                let fallback = format!("org.mpris.MediaPlayer2.lumina.pid{}", std::process::id());
                let _ = conn.request_name(fallback.as_str());
            }

            // Emit PropertiesChanged whenever playback status or metadata changes
            while notify_rx.recv().is_ok() {
                if let Ok(iface_ref) = conn.object_server().interface::<_, MprisPlayer>(path) {
                    let emitter = iface_ref.signal_emitter();
                    let p = iface_ref.get();
                    zbus::block_on(async {
                        let _ = p.playback_status_changed(emitter).await;
                        let _ = p.metadata_changed(emitter).await;
                    });
                }
            }
        });

        Self {
            state,
            rx: cmd_rx,
            notify_tx,
            last_status_key: (false, true, String::new()),
        }
    }

    pub fn update(&mut self, snap: MprisSnapshot) {
        let key = (snap.playing, snap.idle, snap.title.clone());
        if let Ok(mut guard) = self.state.lock() {
            *guard = snap;
        }
        if key != self.last_status_key {
            self.last_status_key = key;
            let _ = self.notify_tx.send(());
        }
    }

    pub fn poll_commands(&self) -> Vec<MprisCommand> {
        let mut cmds = Vec::new();
        while let Ok(c) = self.rx.try_recv() {
            cmds.push(c);
        }
        cmds
    }
}
