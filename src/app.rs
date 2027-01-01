mod home;
mod library;
mod mini;
mod panels;
use crate::bridge::{Action, Inbox};
use crate::media::{Covers, Preview};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use eframe::egui_glow;
use egui::{
    Align, Align2, Area, CentralPanel, Color32, CornerRadius, CursorIcon, Frame, Id, Key, Layout,
    Margin, Order, PaintCallback, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind,
    TextEdit, Ui, Vec2, ViewportCommand, WindowLevel,
};

use crate::icons::SvgIcon;
use crate::mpris::{MprisCommand, MprisController, MprisSnapshot};
use crate::player::MpvPlayer;
use crate::storage::{AppStorage, BrowserCookieSource, Language, QualityPreset};
use crate::theme::{
    self, ACCENT, ACCENT_SOFT, BG_VOID, DANGER, GLASS_BG, GLASS_BORDER, SPONSOR_AMBER, SUCCESS,
    SURFACE_CARD, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, cinematic_seekbar, ease_out_cubic,
    lerp_color, svg_icon_button, toggle_switch_row, volume_slider, with_alpha,
};
use crate::ytdlp::{
    ResolvedStream, clean_display_text, detect_service, find_yt_dlp, format_time, is_ok_ru,
    resolve_ok_ru, sanitize_input_url,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActivePopup {
    None,
    Quality,
    Speed,
    Tracks,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DrawerTab {
    Queue,
    History,
    Later,
    Bookmarks,
}

struct PendingResolve {
    rx: Receiver<Result<ResolvedStream, String>>,
    start_seconds: Option<f64>,
}

// Scoped to a single open request. Dropping it cancels any queued retry.
struct Startup {
    position: Option<f64>,
    retry_at: Option<Instant>,
    retried: bool,
}
impl Startup {
    fn schedule(&mut self, now: Instant) -> bool {
        if self.retried || self.retry_at.is_some() {
            return false;
        }
        self.retry_at = Some(now + Duration::from_millis(1500));
        true
    }
    fn due(&mut self, now: Instant) -> bool {
        if !self.retry_at.is_some_and(|at| now >= at) {
            return false;
        }
        self.retry_at = None;
        self.retried = true;
        true
    }
}

struct Toast {
    text: String,
    created: Instant,
    duration: Duration,
}

pub struct LuminaApp {
    player: MpvPlayer,
    mpris: MprisController,
    storage: AppStorage,
    url_input: String,
    queue_input: String,
    current_url: Option<String>,
    inbox: Inbox,
    covers: Covers,
    preview: Preview,
    sponsor_rx: Option<Receiver<Vec<(f64, f64)>>>,
    undo: Option<(f64, Instant)>,
    picker: Option<Receiver<library::PickedVideos>>,
    search: String,
    mini: Option<mini::Restore>,
    logo: egui::TextureHandle,
    failed_url: Option<String>,
    startup: Option<Startup>,
    failed_position: Option<f64>,
    pending_resolve: Option<PendingResolve>,

    // UI state
    show_home: bool,

    fullscreen: bool,

    show_stats: bool,
    drawer_open: bool,
    drawer_tab: DrawerTab,
    active_popup: ActivePopup,
    dock_anchor: Pos2,

    // Click-outside dismissal tracking
    popup_rect: Option<Rect>,
    drawer_rect: Option<Rect>,
    popup_interacted_this_frame: bool,
    drawer_interacted_this_frame: bool,

    // Pointer / HUD auto-hide & hold-to-2x
    last_pointer_pos: Option<Pos2>,
    last_activity: Instant,
    last_history_save: Instant,
    video_press_started: Option<Instant>,
    hold_2x_active: bool,
    pre_hold_speed: f64,
    suppress_next_video_click: bool,
    toast: Option<Toast>,
}

impl LuminaApp {
    pub fn new(cc: &eframe::CreationContext<'_>, inbox: Inbox) -> Self {
        theme::configure_fonts_and_style(&cc.egui_ctx);

        let storage = AppStorage::load();
        let ytdl_path = find_yt_dlp();

        if let Some(binary) = &ytdl_path {
            crate::ytdlp::probe_node(binary);
        }
        let player = MpvPlayer::new(
            ytdl_path,
            storage.config.hwdec,
            storage.config.low_vram,
            storage.config.volume,
        )
        .expect("Failed to initialize libmpv");

        // libmpv needs its render context before loadfile, even for fast local files.
        if let Ok(mut r) = player.renderer.lock()
            && let Err(e) = r.ensure_initialized(&cc.egui_ctx)
        {
            eprintln!("{e}")
        }
        let logo = image::load_from_memory(crate::APP_ICON_PNG)
            .unwrap()
            .crop_imm(57, 44, 153, 168)
            .to_rgba8();
        let logo = cc.egui_ctx.load_texture(
            "lumina",
            egui::ColorImage::from_rgba_unmultiplied([153, 168], logo.as_raw()),
            Default::default(),
        );
        Self {
            player,
            mpris: MprisController::start(),
            storage,
            url_input: String::new(),
            queue_input: String::new(),
            current_url: None,
            inbox,
            covers: Default::default(),
            preview: Default::default(),
            sponsor_rx: None,
            undo: None,
            picker: None,
            search: String::new(),
            mini: None,
            logo,
            failed_url: None,
            startup: None,
            failed_position: None,
            pending_resolve: None,
            show_home: true,

            fullscreen: false,

            show_stats: false,
            drawer_open: false,
            drawer_tab: DrawerTab::Queue,
            active_popup: ActivePopup::None,
            dock_anchor: Pos2::ZERO,
            popup_rect: None,
            drawer_rect: None,
            popup_interacted_this_frame: false,
            drawer_interacted_this_frame: false,
            last_pointer_pos: None,
            last_activity: Instant::now(),
            last_history_save: Instant::now(),
            video_press_started: None,
            hold_2x_active: false,
            pre_hold_speed: 1.0,
            suppress_next_video_click: false,
            toast: None,
        }
    }

    #[inline]
    fn lang(&self) -> Language {
        self.storage.config.language
    }

    #[inline]
    fn t<'a>(&self, en: &'a str, ru: &'a str) -> &'a str {
        match self.storage.config.language {
            Language::En => en,
            Language::Ru => ru,
        }
    }

    fn show_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some(Toast {
            text: msg.into(),
            created: Instant::now(),
            duration: Duration::from_millis(2000),
        });
    }

    fn set_popup(&mut self, next: ActivePopup) {
        if next != ActivePopup::None {
            self.drawer_open = false;
        }
        self.popup_interacted_this_frame = true;
        self.active_popup = next;
    }

    fn toggle_popup(&mut self, target: ActivePopup) {
        if self.active_popup == target {
            self.set_popup(ActivePopup::None);
        } else {
            self.set_popup(target);
        }
    }

    fn toggle_drawer(&mut self, tab: Option<DrawerTab>) {
        self.set_popup(ActivePopup::None);
        if let Some(t) = tab {
            self.drawer_tab = t;
        }
        self.search.clear();
        self.drawer_open = !self.drawer_open;
        self.drawer_interacted_this_frame = true;
    }

    fn play_url(&mut self, url: String, explicit_start: Option<f64>) {
        let Some(url) = sanitize_input_url(&url) else {
            self.show_toast(self.t(
                "Invalid URL or file not found",
                "Неверная ссылка или файл не найден",
            ));
            return;
        };
        self.save_current_progress();
        self.preview.reset(&url);
        self.undo = None;
        self.failed_url = None;
        self.url_input.clear();
        self.sponsor_rx = if self.storage.config.sponsorblock {
            crate::media::sponsors(&url)
        } else {
            None
        };
        self.player.state.eof_reached = false;
        let resume = explicit_start.or_else(|| self.storage.find_resume_pos(&url));
        let service = self.service(&url);

        self.failed_position = None;
        self.startup = Some(Startup {
            position: resume,
            retry_at: None,
            retried: false,
        });
        self.current_url = Some(url.clone());
        self.show_home = false;
        self.set_popup(ActivePopup::None);
        self.drawer_open = false;
        self.last_activity = Instant::now();
        self.player.state.last_error = None;
        self.player.state.is_loading = true;
        self.player.state.is_idle = false;

        if is_ok_ru(&url) {
            self.player.stop();
            self.player.state.is_loading = true;
            let quality = self.storage.config.quality;
            let url_clone = url.clone();
            let (tx, rx) = mpsc::channel();
            std::thread::spawn(move || {
                let res = resolve_ok_ru(&url_clone, quality);
                let _ = tx.send(res);
            });
            self.pending_resolve = Some(PendingResolve {
                rx,
                start_seconds: resume,
            });
            self.show_toast(self.t(
                "OK.ru · Resolving stream...",
                "OK.ru · Извлечение потока...",
            ));
            return;
        }

        self.pending_resolve = None;
        self.player.apply_ytdl_options(
            &url,
            self.storage.config.quality,
            self.storage.config.cookies,
            None,
        );
        self.player.load_url(&url, resume, None, None, None);

        if let Some(pos) = resume
            && pos > 5.0
        {
            let prefix = self.t("Resuming at", "Продолжение с");
            self.show_toast(format!("{service} · {prefix} {}", format_time(pos)));
        } else {
            let loading = self.t("Loading...", "Загрузка...");
            self.show_toast(format!("{service} · {loading}"));
        }
    }

    fn poll_pending_resolve(&mut self) {
        let Some(ref pending) = self.pending_resolve else {
            return;
        };
        match pending.rx.try_recv() {
            Ok(Ok(stream)) => {
                let start = pending.start_seconds;
                self.pending_resolve = None;
                self.preview.reset(&stream.stream_url);
                self.player.apply_ytdl_options(
                    &stream.stream_url,
                    self.storage.config.quality,
                    self.storage.config.cookies,
                    None,
                );
                self.player.load_url(
                    &stream.stream_url,
                    start,
                    stream.title.as_deref(),
                    stream.referrer.as_deref(),
                    stream.user_agent.as_deref(),
                );
                if let Some(pos) = start
                    && pos > 5.0
                {
                    let prefix = self.t("Resuming at", "Продолжение с");
                    self.show_toast(format!("OK.ru · {prefix} {}", format_time(pos)));
                }
            }
            Ok(Err(err)) => {
                self.pending_resolve = None;
                self.player.state.is_loading = false;
                self.player.state.is_idle = true;
                self.player.state.last_error = Some(err);
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.pending_resolve = None;
                self.player.state.is_loading = false;
                self.player.state.is_idle = true;
                self.player.state.last_error = Some("OK.ru".into());
            }
        }
    }

    fn update_startup(&mut self, ctx: &egui::Context) {
        if self.pending_resolve.is_some() {
            self.player.state.is_loading = true;
            return;
        }
        let Some(url) = self.current_url.as_deref() else {
            return;
        };
        let now = Instant::now();
        if let Some(start) = &mut self.startup
            && start.retry_at.is_some()
        {
            // Never reopen a video in the background after the user has left it.
            if self.show_home {
                self.close_video();
                return;
            }
            if start.due(now) {
                self.player.apply_ytdl_options(
                    url,
                    self.storage.config.quality,
                    self.storage.config.cookies,
                    Some(start.position.unwrap_or_default()),
                );
                // For OK.ru the first attempt used the native resolver. Retry the
                // original page via mpv/yt-dlp instead of reusing an expired URL.
                let sponsors = std::mem::take(&mut self.player.state.sponsors);
                self.player.load_url(url, start.position, None, None, None);
                self.player.state.sponsors = sponsors;
            } else {
                self.player.state.is_loading = true;
            }
            return;
        }
        if !self.player.state.is_idle && !self.player.state.is_loading {
            self.startup = None;
        }
        if !self.player.state.is_idle || self.player.state.last_error.is_none() {
            return;
        }
        if !self.show_home
            && (url.starts_with("https://") || url.starts_with("http://"))
            && (self.player.retryable_load_error() || is_ok_ru(url))
            && let Some(start) = &mut self.startup
            && start.schedule(now)
        {
            self.player.state.is_loading = true;
            self.player.state.eof_reached = false;
            self.toast = None;
            return;
        }
        self.failed_position =
            self.startup.take().and_then(|s| s.position).or_else(|| {
                (self.player.state.time_pos > 0.).then_some(self.player.state.time_pos)
            });
        self.failed_url = self.current_url.take();
        self.show_home = true;
        self.drawer_open = false;
        self.set_popup(ActivePopup::None);
        self.toast = None;
        if self.fullscreen {
            self.toggle_fullscreen(ctx);
        }
    }

    fn paste_and_play(&mut self) {
        match arboard::Clipboard::new().and_then(|mut cb| cb.get_text()) {
            Ok(text) => self.submit(&text, Action::Play),
            Err(_) => {
                self.show_toast(self.t(
                    "Could not read clipboard",
                    "Не удалось прочитать буфер обмена",
                ));
            }
        }
    }

    fn switch_quality(&mut self, preset: QualityPreset) {
        self.storage.config.quality = preset;
        self.storage.save();

        let q_label = preset.label(self.lang());
        let prefix = self.t("Quality", "Качество");
        if let Some(url) = self.current_url.clone()
            && !self.show_home
        {
            let pos = self.player.state.time_pos;
            self.play_url(url, Some(pos));
            self.show_toast(format!("{prefix}: {q_label}"));
        } else {
            self.show_toast(format!("{prefix}: {q_label}"));
        }
    }

    fn close_video(&mut self) {
        self.save_current_progress();
        self.pending_resolve = None;
        self.startup = None;
        self.current_url = None;
        self.undo = None;
        self.sponsor_rx = None;
        self.player.stop();
        self.show_home = true;
        self.drawer_open = false;
        self.set_popup(ActivePopup::None);
    }

    fn save_current_progress(&mut self) {
        if let Some(url) = self.current_url.clone()
            && !self.player.state.is_idle
            && !self.player.state.is_loading
            && self.player.state.time_pos > 1.0
        {
            let service = self.service(&url);
            let title = self.player.state.media_title.clone();
            let pos = self.player.state.time_pos;
            let dur = self.player.state.duration;
            self.storage.upsert_history(&url, &title, service, pos, dur);
            self.storage.config.volume = self.player.state.volume;
            self.storage.save();
        }
    }

    fn toggle_fullscreen(&mut self, ctx: &egui::Context) {
        self.fullscreen = !self.fullscreen;
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.fullscreen));
        self.last_activity = Instant::now();
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let dropped: Vec<String> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| {
                    f.path
                        .as_ref()
                        .map(|p| p.to_string_lossy().into_owned())
                        .or_else(|| (!f.name.is_empty()).then(|| f.name.clone()))
                })
                .collect()
        });
        if let Some(first) = dropped.first() {
            // If dropping a subtitle file while a video is loaded, attach it as a subtitle track
            let is_sub = |p: &str| {
                let l = p.to_lowercase();
                l.ends_with(".srt")
                    || l.ends_with(".ass")
                    || l.ends_with(".ssa")
                    || l.ends_with(".vtt")
                    || l.ends_with(".sub")
            };
            if is_sub(first) && !self.player.state.is_idle {
                self.player.add_subtitle_file(first);
                self.player.refresh_tracks_and_chapters();
                self.show_toast(self.t("Subtitles loaded", "Субтитры загружены"));
                return;
            }
            self.submit(
                &dropped
                    .into_iter()
                    .filter(|s| !is_sub(s))
                    .collect::<Vec<_>>()
                    .join("\n"),
                Action::Play,
            );
            return;
        }
        let composer = ctx.memory(|m| m.has_focus(Id::new("composer_input")));
        if !ctx.wants_keyboard_input() || composer {
            let pasted = ctx.input_mut(|i| {
                let index = i
                    .events
                    .iter()
                    .position(|e| matches!(e, egui::Event::Paste(_)))?;
                if let egui::Event::Paste(s) = i.events.remove(index) {
                    Some(s)
                } else {
                    None
                }
            });
            if let Some(text) = pasted {
                ctx.memory_mut(|m| m.surrender_focus(Id::new("composer_input")));
                let action = match (self.drawer_open, self.drawer_tab) {
                    (true, DrawerTab::Queue) => Action::Queue,
                    (true, DrawerTab::Later) => Action::Later,
                    _ => Action::Play,
                };
                self.submit(&text, action);
                return;
            }
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if ctx.memory(|m| m.any_popup_open()) {
                return;
            }
            if self.drawer_open || self.active_popup != ActivePopup::None {
                self.drawer_open = false;
                self.set_popup(ActivePopup::None);
                return;
            }
        }
        if ctx.wants_keyboard_input() {
            return;
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::O)) {
            self.pick_files(ctx);
            return;
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::B)) {
            if self.mini.is_some() {
                self.toggle_mini(ctx);
            }
            self.open_library(DrawerTab::Bookmarks);
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.mini.is_some() {
                self.toggle_mini(ctx);
            } else if self.fullscreen {
                self.toggle_fullscreen(ctx);
            }
        }

        if self.show_home {
            return;
        }

        if ctx.input(|i| i.key_pressed(Key::B)) {
            self.bookmark();
        }
        if ctx.input(|i| i.key_pressed(Key::W)) {
            self.save_later();
        }
        if ctx.input(|i| i.key_pressed(Key::Z)) {
            self.undo_skip();
        }
        if ctx.input(|i| i.key_pressed(Key::Space) || i.key_pressed(Key::K)) {
            self.player.toggle_pause();
            self.last_activity = Instant::now();
            self.show_toast(if self.player.state.is_paused {
                self.t("Paused", "Пауза")
            } else {
                self.t("Playing", "Воспроизведение")
            });
        }

        if ctx.input(|i| i.key_pressed(Key::ArrowLeft)) {
            let delta = if ctx.input(|i| i.modifiers.shift) {
                -10.0
            } else {
                -5.0
            };
            self.player.seek_relative(delta);
            self.last_activity = Instant::now();
            let unit = self.t("s", " сек");
            self.show_toast(format!("{delta:.0}{unit}"));
        }

        if ctx.input(|i| i.key_pressed(Key::ArrowRight)) {
            let delta = if ctx.input(|i| i.modifiers.shift) {
                10.0
            } else {
                5.0
            };
            self.player.seek_relative(delta);
            self.last_activity = Instant::now();
            let unit = self.t("s", " сек");
            self.show_toast(format!("+{delta:.0}{unit}"));
        }

        if ctx.input(|i| i.key_pressed(Key::J)) {
            self.player.seek_relative(-10.0);
            self.last_activity = Instant::now();
            self.show_toast(self.t("-10s", "-10 сек"));
        }

        if ctx.input(|i| i.key_pressed(Key::L)) {
            self.player.seek_relative(10.0);
            self.last_activity = Instant::now();
            self.show_toast(self.t("+10s", "+10 сек"));
        }

        if ctx.input(|i| i.key_pressed(Key::ArrowUp)) {
            let next = (self.player.state.volume + 5.0).min(150.0);
            self.player.set_volume(next);
            self.player.set_muted(false);
            self.last_activity = Instant::now();
            let lbl = self.t("Volume", "Громкость");
            self.show_toast(format!("{lbl} {:.0}%", next));
        }

        if ctx.input(|i| i.key_pressed(Key::ArrowDown)) {
            let next = (self.player.state.volume - 5.0).max(0.0);
            self.player.set_volume(next);
            self.player.set_muted(false);
            self.last_activity = Instant::now();
            let lbl = self.t("Volume", "Громкость");
            self.show_toast(format!("{lbl} {:.0}%", next));
        }

        if ctx.input(|i| i.key_pressed(Key::M)) {
            self.player.toggle_mute();
            self.last_activity = Instant::now();
            self.show_toast(if self.player.state.muted {
                self.t("Muted", "Звук выкл")
            } else {
                self.t("Unmuted", "Звук вкл")
            });
        }

        if self.mini.is_none() && ctx.input(|i| i.key_pressed(Key::F)) {
            self.toggle_fullscreen(ctx);
        }

        if ctx.input(|i| i.key_pressed(Key::I)) {
            self.show_stats = !self.show_stats;
        }

        if ctx.input(|i| i.key_pressed(Key::P)) {
            self.toggle_mini(ctx);
        }

        if ctx.input(|i| i.key_pressed(Key::C)) {
            self.player.refresh_tracks_and_chapters();
            let active_sub = self.player.state.sub_tracks.iter().any(|t| t.selected);
            if active_sub {
                self.player.set_sub_track(None);
                self.show_toast(self.t("Subtitles: Off", "Субтитры: Выкл"));
            } else if let Some(first) = self.player.state.sub_tracks.first() {
                let id = first.id;
                self.player.set_sub_track(Some(id));
                self.show_toast(self.t("Subtitles: On", "Субтитры: Вкл"));
            } else {
                self.show_toast(self.t("No subtitles available", "Субтитры не найдены"));
            }
            self.player.refresh_tracks_and_chapters();
        }

        if ctx.input(|i| i.key_pressed(Key::OpenBracket)) {
            let next = (self.player.state.speed - 0.25).max(0.25);
            self.player.set_speed(next);
            let lbl = self.t("Speed", "Скорость");
            self.show_toast(format!("{lbl} {next:.2}x"));
        }

        if ctx.input(|i| i.key_pressed(Key::CloseBracket)) {
            let next = (self.player.state.speed + 0.25).min(3.0);
            self.player.set_speed(next);
            let lbl = self.t("Speed", "Скорость");
            self.show_toast(format!("{lbl} {next:.2}x"));
        }
    }

    fn handle_click_outside_dismiss(&mut self, ctx: &egui::Context) {
        let release_pos = ctx.input(|i| {
            if i.pointer.any_click() {
                i.pointer.interact_pos().or_else(|| i.pointer.hover_pos())
            } else {
                None
            }
        });

        let Some(pos) = release_pos else {
            return;
        };

        if self.active_popup != ActivePopup::None
            && !self.popup_interacted_this_frame
            && let Some(rect) = self.popup_rect
            && !rect.contains(pos)
        {
            self.active_popup = ActivePopup::None;
        }

        if self.drawer_open
            && !self.drawer_interacted_this_frame
            && let Some(rect) = self.drawer_rect
            && !rect.contains(pos)
        {
            self.drawer_open = false;
        }
    }

    fn handle_mpris(&mut self) {
        for cmd in self.mpris.poll_commands() {
            match cmd {
                MprisCommand::Play => {
                    if !self.player.state.is_idle {
                        self.player.set_paused(false);
                        self.show_toast(self.t("Playing", "Воспроизведение"));
                    }
                }
                MprisCommand::Pause => {
                    if !self.player.state.is_idle {
                        self.player.set_paused(true);
                        self.show_toast(self.t("Paused", "Пауза"));
                    }
                }
                MprisCommand::PlayPause => {
                    if !self.player.state.is_idle {
                        self.player.toggle_pause();
                        self.show_toast(if self.player.state.is_paused {
                            self.t("Paused", "Пауза")
                        } else {
                            self.t("Playing", "Воспроизведение")
                        });
                    }
                }
                MprisCommand::Stop => self.close_video(),
                MprisCommand::Next => {
                    if let Some(next) = self.storage.queue.pop_front() {
                        self.storage.save();
                        self.play_url(next, None);
                    }
                }
                MprisCommand::Previous => {
                    if !self.player.state.is_idle {
                        self.player.seek_absolute(0.0);
                    }
                }
                MprisCommand::Seek(delta) => {
                    if !self.player.state.is_idle {
                        self.player.seek_relative(delta);
                    }
                }
                MprisCommand::SetPosition(pos) => {
                    if !self.player.state.is_idle {
                        self.player.seek_absolute(pos);
                    }
                }
                MprisCommand::SetVolume(v) => {
                    self.player.set_volume((v * 100.0).clamp(0.0, 150.0));
                }
            }
        }

        self.mpris.update(MprisSnapshot {
            playing: !self.player.state.is_idle && !self.player.state.is_paused,
            idle: self.player.state.is_idle,
            title: self.player.state.media_title.clone(),
            url: self.current_url.clone().unwrap_or_default(),
            duration_secs: self.player.state.duration,
            position_secs: self.player.state.time_pos,
            volume: (self.player.state.volume / 100.0).clamp(0.0, 1.5),
        });
    }

    fn update_pointer_activity(&mut self, ctx: &egui::Context) {
        let pos = ctx.input(|i| i.pointer.hover_pos());
        if pos != self.last_pointer_pos && pos.is_some() {
            self.last_pointer_pos = pos;
            self.last_activity = Instant::now();
        }
        if ctx.input(|i| i.pointer.any_pressed()) {
            self.last_activity = Instant::now();
        }
    }

    fn render_video_view(&mut self, ctx: &egui::Context) {
        let inactive_secs = self.last_activity.elapsed().as_secs_f32();
        let pointer_in_window = ctx.input(|i| i.pointer.hover_pos().is_some());
        let hud_wanted = self.player.state.is_paused
            || self.player.state.is_loading
            || self.player.state.is_buffering
            || self.drawer_open
            || self.active_popup != ActivePopup::None
            || (pointer_in_window && inactive_secs < 2.4);

        let hud_raw = ctx.animate_bool_with_time(Id::new("hud_fade"), hud_wanted, 0.24);
        let hud_t = ease_out_cubic(hud_raw);

        if hud_t < 0.02 && !self.player.state.is_paused {
            ctx.set_cursor_icon(CursorIcon::None);
        }

        CentralPanel::default()
            .frame(Frame::NONE.fill(Color32::BLACK))
            .show(ctx, |ui| {
                let full_rect = ui.max_rect();
                let resp = ui.allocate_rect(full_rect, Sense::click_and_drag());

                let renderer = Arc::clone(&self.player.renderer);
                let egui_ctx = ctx.clone();
                let cb = egui_glow::CallbackFn::new(move |info, painter| {
                    let vp = info.viewport_in_pixels();
                    if let Ok(mut r) = renderer.lock() {
                        r.paint(
                            painter.gl(),
                            &egui_ctx,
                            vp.left_px,
                            vp.from_bottom_px,
                            vp.width_px,
                            vp.height_px,
                        );
                    }
                });
                ui.painter().add(PaintCallback {
                    rect: full_rect,
                    callback: Arc::new(cb),
                });

                // YouTube-style hold-to-2x speed when holding primary mouse button on video.
                // Once engaged, stay in 2x strictly until the physical primary button is released
                // (so slight cursor tremor or HUD fade never interrupts a long hold).
                let primary_down = ctx.input(|i| i.pointer.primary_down());

                if self.mini.is_some() {
                    if resp.drag_started() {
                        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    }
                    if resp.double_clicked() {
                        self.toggle_mini(ctx);
                    }
                } else {
                    if self.hold_2x_active {
                        if !primary_down {
                            self.hold_2x_active = false;
                            self.video_press_started = None;
                            self.player.set_speed(self.pre_hold_speed);
                        }
                    } else if resp.is_pointer_button_down_on()
                        && primary_down
                        && !self.player.state.is_paused
                        && self.active_popup == ActivePopup::None
                        && !self.drawer_open
                    {
                        let started = *self.video_press_started.get_or_insert_with(Instant::now);
                        if started.elapsed() >= Duration::from_millis(240) {
                            self.hold_2x_active = true;
                            self.pre_hold_speed = self.player.state.speed;
                            self.player.set_speed(2.0);
                            self.suppress_next_video_click = true;
                        } else {
                            ctx.request_repaint_after(Duration::from_millis(20));
                        }
                    } else if !primary_down {
                        self.video_press_started = None;
                    }

                    if resp.double_clicked() {
                        self.player.toggle_pause(); // restore state after first click
                        self.suppress_next_video_click = false;
                        self.toggle_fullscreen(ctx);
                    } else if resp.clicked() {
                        if self.suppress_next_video_click {
                            self.suppress_next_video_click = false;
                        } else if self.active_popup != ActivePopup::None {
                            self.set_popup(ActivePopup::None);
                        } else if self.drawer_open {
                            self.drawer_open = false;
                        } else {
                            self.player.toggle_pause();
                            self.last_activity = Instant::now();
                            self.show_toast(if self.player.state.is_paused {
                                self.t("Paused", "Пауза")
                            } else {
                                self.t("Playing", "Воспроизведение")
                            });
                        }
                    }
                }
                // Floating "2×" pill while holding mouse button on video
                let hold_t = ease_out_cubic(ctx.animate_bool_with_time(
                    Id::new("hold_2x_pill"),
                    self.hold_2x_active,
                    0.14,
                ));
                if hold_t > 0.02 {
                    let pill_text = self.t("2× Speed", "2× Скорость");
                    Area::new(Id::new("hold_2x_overlay"))
                        .order(Order::Tooltip)
                        .anchor(
                            Align2::CENTER_TOP,
                            Vec2::new(0.0, 24.0 - 8.0 * (1.0 - hold_t)),
                        )
                        .interactable(false)
                        .show(ctx, |ui| {
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                            Frame::NONE
                                .fill(with_alpha(
                                    Color32::from_rgb(10, 13, 20),
                                    (232.0 * hold_t) as u8,
                                ))
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    with_alpha(ACCENT, (130.0 * hold_t) as u8),
                                ))
                                .corner_radius(CornerRadius::same(14))
                                .inner_margin(Margin::symmetric(14, 6))
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(pill_text).size(13.0).color(with_alpha(
                                                ACCENT_SOFT,
                                                (255.0 * hold_t) as u8,
                                            )),
                                        )
                                        .extend(),
                                    );
                                });
                        });
                }

                if resp.hovered() {
                    let scroll_y = ctx.input(|i| i.smooth_scroll_delta.y);
                    if scroll_y.abs() > 1.0 {
                        let delta = if scroll_y > 0.0 { 5.0 } else { -5.0 };
                        let next = (self.player.state.volume + delta).clamp(0.0, 150.0);
                        self.player.set_volume(next);
                        self.player.set_muted(false);
                        self.last_activity = Instant::now();
                        let lbl = self.t("Volume", "Громкость");
                        self.show_toast(format!("{lbl} {:.0}%", next));
                    }
                }

                if hud_t > 0.01 {
                    paint_vertical_scrim(ui.painter(), full_rect, true, 115.0, hud_t);
                    paint_vertical_scrim(ui.painter(), full_rect, false, 160.0, hud_t);
                }

                if self.player.state.is_loading || self.player.state.is_buffering {
                    let msg = if self
                        .startup
                        .as_ref()
                        .is_some_and(|s| s.retry_at.is_some() || s.retried)
                    {
                        self.t("Retrying stream…", "Повторное подключение…")
                    } else if self.pending_resolve.is_some() {
                        self.t("Resolving OK.ru stream...", "Извлечение потока OK.ru...")
                    } else if self.player.state.is_loading {
                        self.t("Loading stream...", "Загрузка потока...")
                    } else {
                        self.t("Buffering...", "Буферизация...")
                    };
                    Area::new(Id::new("loading_overlay"))
                        .order(Order::Foreground)
                        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                        .show(ctx, |ui| {
                            Frame::NONE
                                .fill(GLASS_BG)
                                .stroke(Stroke::new(1.0_f32, GLASS_BORDER))
                                .corner_radius(CornerRadius::same(14))
                                .inner_margin(Margin::symmetric(18, 11))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                                        ui.spinner();
                                        ui.add_space(6.0);
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(msg).size(13.0).color(TEXT_PRIMARY),
                                            )
                                            .extend(),
                                        );
                                    });
                                });
                        });
                }
            });

        if self.mini.is_some() {
            if hud_t > 0.01 {
                self.mini_hud(ctx, hud_t);
            }
            return;
        }
        if hud_t > 0.01 {
            self.render_top_hud(ctx, hud_t);
            self.render_bottom_dock(ctx, hud_t);
        }

        if self.show_stats {
            self.render_stats_overlay(ctx);
        }
    }

    fn render_top_hud(&mut self, ctx: &egui::Context, t: f32) {
        let screen = ctx.screen_rect();
        let pad = 18.0;
        let slide_y = -14.0 * (1.0 - t);

        Area::new(Id::new("top_hud"))
            .order(Order::Foreground)
            .fixed_pos(Pos2::new(pad, pad + slide_y))
            .show(ctx, |ui| {
                ui.set_width((screen.width() - pad * 2.0).max(320.0));
                ui.horizontal(|ui| {
                    Frame::NONE
                        .fill(with_alpha(Color32::from_rgb(10, 13, 20), (208.0 * t) as u8))
                        .stroke(Stroke::new(
                            1.0_f32,
                            with_alpha(ACCENT_SOFT, (28.0 * t) as u8),
                        ))
                        .corner_radius(CornerRadius::same(14))
                        .inner_margin(Margin::symmetric(8, 5))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let minimize = self.t("Minimize video", "Свернуть видео");
                                if svg_icon_button(
                                    ui,
                                    SvgIcon::Minimize,
                                    30.0,
                                    16.0,
                                    false,
                                    t,
                                    minimize,
                                )
                                .clicked()
                                {
                                    self.save_current_progress();
                                    self.player.set_paused(true);
                                    self.show_home = true;
                                    self.set_popup(ActivePopup::None);
                                }

                                let close = self.t("Close video", "Закрыть видео");
                                if svg_icon_button(ui, SvgIcon::Close, 30.0, 16.0, false, t, close)
                                    .clicked()
                                {
                                    self.close_video();
                                }

                                if let Some(ref url) = self.current_url {
                                    let (_, color) = detect_service(url);
                                    let svc = self.service(url);
                                    Frame::NONE
                                        .fill(with_alpha(color, (32.0 * t) as u8))
                                        .corner_radius(CornerRadius::same(7))
                                        .inner_margin(Margin::symmetric(7, 2))
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new(svc)
                                                    .size(11.0)
                                                    .color(with_alpha(color, (245.0 * t) as u8)),
                                            );
                                        });
                                }

                                let raw_title = clean_display_text(
                                    if !self.player.state.media_title.is_empty() {
                                        &self.player.state.media_title
                                    } else {
                                        self.current_url.as_deref().unwrap_or("")
                                    },
                                );
                                // Leave room for the four controls on the right.
                                let title_width =
                                    (screen.right() - pad - 266.0 - ui.cursor().left())
                                        .clamp(0.0, 460.0);
                                ui.allocate_ui(Vec2::new(title_width, 30.0), |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(raw_title)
                                                .size(13.0)
                                                .color(with_alpha(TEXT_PRIMARY, (245.0 * t) as u8)),
                                        )
                                        .truncate(),
                                    );
                                });
                            });
                        });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        Frame::NONE
                            .fill(with_alpha(Color32::from_rgb(10, 13, 20), (208.0 * t) as u8))
                            .stroke(Stroke::new(
                                1.0_f32,
                                with_alpha(ACCENT_SOFT, (28.0 * t) as u8),
                            ))
                            .corner_radius(CornerRadius::same(14))
                            .inner_margin(Margin::symmetric(6, 5))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    if svg_icon_button(
                                        ui,
                                        SvgIcon::Bookmark,
                                        30.,
                                        17.,
                                        false,
                                        t,
                                        self.t("Bookmark (B)", "Добавить закладку (B)"),
                                    )
                                    .clicked()
                                    {
                                        self.bookmark();
                                    }
                                    if svg_icon_button(
                                        ui,
                                        SvgIcon::Clock,
                                        30.,
                                        17.,
                                        self.current_url
                                            .as_ref()
                                            .is_some_and(|url| self.storage.later.contains(url)),
                                        t,
                                        self.t("Watch later (W)", "Смотреть позже (W)"),
                                    )
                                    .clicked()
                                    {
                                        self.save_later();
                                    }
                                    let set_tip = self.t("Settings", "Настройки");
                                    if svg_icon_button(
                                        ui,
                                        SvgIcon::Settings,
                                        30.0,
                                        16.0,
                                        self.active_popup == ActivePopup::Settings,
                                        t,
                                        set_tip,
                                    )
                                    .clicked()
                                    {
                                        self.toggle_popup(ActivePopup::Settings);
                                    }

                                    let q_tip = self.t("Queue & History", "Очередь и история");
                                    if svg_icon_button(
                                        ui,
                                        SvgIcon::Queue,
                                        30.0,
                                        16.0,
                                        self.drawer_open,
                                        t,
                                        q_tip,
                                    )
                                    .clicked()
                                    {
                                        self.toggle_drawer(None);
                                    }

                                    let st_tip =
                                        self.t("Stream Stats (I)", "Статистика потока (I)");
                                    if svg_icon_button(
                                        ui,
                                        SvgIcon::Stats,
                                        30.0,
                                        16.0,
                                        self.show_stats,
                                        t,
                                        st_tip,
                                    )
                                    .clicked()
                                    {
                                        self.show_stats = !self.show_stats;
                                    }

                                    let p_tip = self.t(
                                        "Open URL from clipboard (Ctrl+V)",
                                        "Открыть ссылку из буфера (Ctrl+V)",
                                    );
                                    if svg_icon_button(
                                        ui,
                                        SvgIcon::Clipboard,
                                        30.0,
                                        16.0,
                                        false,
                                        t,
                                        p_tip,
                                    )
                                    .clicked()
                                    {
                                        self.paste_and_play();
                                    }
                                });
                            });
                    });
                });
            });
    }

    fn render_bottom_dock(&mut self, ctx: &egui::Context, t: f32) {
        let screen = ctx.screen_rect();
        let dock_w = (screen.width() - 48.0).clamp(360.0, 900.0);
        let slide_y = 18.0 * (1.0 - t);

        let dock = Area::new(Id::new("bottom_dock"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -20.0 + slide_y))
            .show(ctx, |ui| {
                Frame::NONE
                    .fill(with_alpha(Color32::from_rgb(10, 13, 20), (222.0 * t) as u8))
                    .stroke(Stroke::new(
                        1.0_f32,
                        with_alpha(ACCENT_SOFT, (30.0 * t) as u8),
                    ))
                    .corner_radius(CornerRadius::same(18))
                    .inner_margin(Margin::symmetric(16, 10))
                    .show(ui, |ui| {
                        ui.set_width(dock_w - 32.0);

                        if let Some(active) = self
                            .player
                            .state
                            .chapters
                            .iter()
                            .rev()
                            .find(|c| c.time <= self.player.state.time_pos)
                        {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format_time(active.time)).color(ACCENT_SOFT),
                                );
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&active.title).color(TEXT_PRIMARY),
                                    )
                                    .truncate(),
                                );
                            });
                        }
                        if let Some(target) =
                            cinematic_seekbar(ui, &self.player.state, &mut self.preview, t)
                        {
                            self.player.seek_absolute(target);
                            self.last_activity = Instant::now();
                        }

                        ui.add_space(4.0);

                        ui.horizontal(|ui| {
                            let pp_icon = if self.player.state.is_paused {
                                SvgIcon::Play
                            } else {
                                SvgIcon::Pause
                            };
                            let pp_tip =
                                self.t("Play / Pause (Space)", "Пауза / Воспроизведение (Space)");
                            if svg_icon_button(ui, pp_icon, 34.0, 18.0, false, t, pp_tip).clicked()
                            {
                                self.player.toggle_pause();
                            }

                            let back_tip = self.t("-10s (J)", "-10 сек (J)");
                            if svg_icon_button(ui, SvgIcon::Rewind, 30.0, 16.0, false, t, back_tip)
                                .clicked()
                            {
                                self.player.seek_relative(-10.0);
                            }

                            let fwd_tip = self.t("+10s (L)", "+10 сек (L)");
                            if svg_icon_button(ui, SvgIcon::Forward, 30.0, 16.0, false, t, fwd_tip)
                                .clicked()
                            {
                                self.player.seek_relative(10.0);
                            }

                            ui.add_space(4.0);

                            let vol_icon =
                                if self.player.state.muted || self.player.state.volume < 0.5 {
                                    SvgIcon::VolumeMute
                                } else {
                                    SvgIcon::Volume
                                };
                            let vol_tip = self.t("Mute (M)", "Звук (M)");
                            if svg_icon_button(
                                ui,
                                vol_icon,
                                30.0,
                                16.0,
                                self.player.state.muted,
                                t,
                                vol_tip,
                            )
                            .clicked()
                            {
                                self.player.toggle_mute();
                            }
                            if dock_w >= 690.
                                && let Some(v) = volume_slider(
                                    ui,
                                    self.player.state.volume,
                                    self.player.state.muted,
                                    t,
                                )
                            {
                                self.player.set_volume(v);
                                if v > 0.5 && self.player.state.muted {
                                    self.player.set_muted(false);
                                }
                            }

                            ui.add_space(8.0);

                            let cur = format_time(self.player.state.time_pos);
                            let dur = format_time(self.player.state.duration);
                            ui.label(
                                RichText::new(format!("{cur} / {dur}"))
                                    .size(12.0)
                                    .monospace()
                                    .color(with_alpha(TEXT_SECONDARY, (240.0 * t) as u8)),
                            );

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let fs_icon = if self.fullscreen {
                                    SvgIcon::ExitFullscreen
                                } else {
                                    SvgIcon::Fullscreen
                                };
                                let fs_tip = self.t("Fullscreen (F)", "Полный экран (F)");
                                if svg_icon_button(
                                    ui,
                                    fs_icon,
                                    30.0,
                                    16.0,
                                    self.fullscreen,
                                    t,
                                    fs_tip,
                                )
                                .clicked()
                                {
                                    self.toggle_fullscreen(ctx);
                                }

                                let pin_tip = self.t("Mini player (P)", "Мини-плеер (P)");
                                if svg_icon_button(
                                    ui,
                                    SvgIcon::Pin,
                                    30.0,
                                    16.0,
                                    self.mini.is_some(),
                                    t,
                                    pin_tip,
                                )
                                .clicked()
                                {
                                    self.toggle_mini(ctx);
                                }

                                // Always show CC / Subtitles & Audio tracks button
                                let sub_enabled =
                                    self.player.state.sub_tracks.iter().any(|tr| tr.selected);
                                let tr_active =
                                    self.active_popup == ActivePopup::Tracks || sub_enabled;
                                let tr_lbl =
                                    if dock_w >= 690. && self.player.state.audio_tracks.len() > 1 {
                                        self.t("CC / Audio", "CC / Аудио")
                                    } else {
                                        "CC"
                                    };
                                let btn = pill_button(ui, tr_lbl, tr_active, t);
                                if btn.clicked() {
                                    self.player.refresh_tracks_and_chapters();
                                    self.toggle_popup(ActivePopup::Tracks);
                                }
                                if self.active_popup == ActivePopup::Tracks {
                                    self.dock_anchor.x = btn.rect.center().x;
                                }

                                let q_label = if self.player.state.video_height > 0 {
                                    format!("{}p", self.player.state.video_height)
                                } else {
                                    self.storage.config.quality.label(self.lang()).to_string()
                                };
                                let q_active = self.active_popup == ActivePopup::Quality;
                                let btn = pill_button(ui, &q_label, q_active, t);
                                if btn.clicked() {
                                    self.toggle_popup(ActivePopup::Quality);
                                }
                                if self.active_popup == ActivePopup::Quality {
                                    self.dock_anchor.x = btn.rect.center().x;
                                }

                                let sp_label = if (self.player.state.speed - 1.0).abs() < 0.01 {
                                    "1x".to_string()
                                } else {
                                    let s = format!("{:.2}", self.player.state.speed);
                                    format!("{}x", s.trim_end_matches('0').trim_end_matches('.'))
                                };
                                let sp_active = self.active_popup == ActivePopup::Speed;
                                let btn = pill_button(ui, &sp_label, sp_active, t);
                                if btn.clicked() {
                                    self.toggle_popup(ActivePopup::Speed);
                                }
                                if self.active_popup == ActivePopup::Speed {
                                    self.dock_anchor.x = btn.rect.center().x;
                                }
                            });
                        });
                    });
            });
        self.dock_anchor.y = dock.response.rect.top() - 8.;
    }

    fn render_popups(&mut self, ctx: &egui::Context) {
        let which = self.active_popup;
        let width = match which {
            ActivePopup::None => {
                self.popup_rect = None;
                return;
            }
            ActivePopup::Settings => {
                self.popup_rect = Some(self.settings(ctx));
                return;
            }
            ActivePopup::Speed => 166.,
            ActivePopup::Quality => 208.,
            ActivePopup::Tracks => 256.,
        };
        let anchor = self.dock_anchor;
        let area = Area::new(Id::new(("dock-menu", which as u8)))
            .order(Order::Tooltip)
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(anchor)
            .constrain_to(ctx.screen_rect().shrink(8.))
            .show(ctx, |ui| {
                Frame::popup(ui.style())
                    .inner_margin(10)
                    .corner_radius(13)
                    .show(ui, |ui| {
                        ui.set_width(width);
                        ui.set_max_height((anchor.y - 34.).max(60.));
                        ui.spacing_mut().item_spacing.y = 2.;
                        ScrollArea::vertical()
                            .max_height((anchor.y - 34.).max(60.))
                            .show(ui, |ui| {
                                self.dock_menu(ui, which);
                            });
                    });
            });
        self.popup_rect = Some(area.response.rect);
    }
    fn dock_menu(&mut self, ui: &mut Ui, which: ActivePopup) {
        match which {
            ActivePopup::Quality => {
                ui.label(
                    RichText::new(self.t("Video quality", "Качество видео"))
                        .font(home::font(13., "semibold"))
                        .color(TEXT_SECONDARY),
                );
                ui.add_space(6.);
                for preset in QualityPreset::ALL {
                    let selected = self.storage.config.quality == preset;
                    if menu_row(ui, preset.long_label(self.lang()), selected, 1.).clicked() {
                        self.set_popup(ActivePopup::None);
                        if !selected {
                            self.switch_quality(preset);
                        }
                    }
                }
            }
            ActivePopup::Speed => {
                ui.label(
                    RichText::new(self.t("Playback speed", "Скорость"))
                        .font(home::font(13., "semibold"))
                        .color(TEXT_SECONDARY),
                );
                ui.add_space(6.);
                for speed in [0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0] {
                    let selected = (self.player.state.speed - speed).abs() < 0.02;
                    let label = if (speed - 1.).abs() < 0.01 {
                        self.t("1x (Normal)", "1x (Обычная)").to_string()
                    } else {
                        format!("{speed}x")
                    };
                    if menu_row(ui, &label, selected, 1.).clicked() {
                        self.player.set_speed(speed);
                        self.set_popup(ActivePopup::None);
                    }
                }
            }
            ActivePopup::Tracks => {
                if !self.player.state.audio_tracks.is_empty() {
                    ui.label(
                        RichText::new(self.t("Audio Track", "Аудиодорожка"))
                            .size(12.0)
                            .color(TEXT_SECONDARY),
                    );
                    ui.add_space(4.0);
                    let tracks = self.player.state.audio_tracks.clone();
                    for tr in tracks {
                        let label = format!(
                            "#{} {} {}",
                            tr.id,
                            if tr.lang.is_empty() { "und" } else { &tr.lang },
                            if tr.title.is_empty() {
                                &tr.codec
                            } else {
                                &tr.title
                            }
                        );
                        if menu_row(ui, &label, tr.selected, 1.).clicked() {
                            self.player.set_audio_track(tr.id);
                            self.player.refresh_tracks_and_chapters();
                            self.set_popup(ActivePopup::None);
                        }
                    }
                }

                ui.add_space(if self.player.state.audio_tracks.is_empty() {
                    0.0
                } else {
                    8.0
                });
                ui.label(
                    RichText::new(self.t("Subtitles", "Субтитры"))
                        .size(12.0)
                        .color(TEXT_SECONDARY),
                );
                ui.add_space(4.0);
                if self.player.state.sub_tracks.is_empty() {
                    ui.label(
                        RichText::new(self.t(
                            "No subtitles in stream — drop an .srt / .vtt file onto the window",
                            "В потоке нет субтитров — перетащите файл .srt / .vtt в окно",
                        ))
                        .size(11.5)
                        .color(TEXT_MUTED),
                    );
                } else {
                    let any_sel = self.player.state.sub_tracks.iter().any(|t| t.selected);
                    if menu_row(ui, self.t("Off", "Выключены"), !any_sel, 1.).clicked() {
                        self.player.set_sub_track(None);
                        self.player.refresh_tracks_and_chapters();
                        self.set_popup(ActivePopup::None);
                    }
                    let subs = self.player.state.sub_tracks.clone();
                    for tr in subs {
                        let label = format!(
                            "#{} {} {}",
                            tr.id,
                            if tr.lang.is_empty() { "sub" } else { &tr.lang },
                            tr.title
                        );
                        if menu_row(ui, &label, tr.selected, 1.).clicked() {
                            self.player.set_sub_track(Some(tr.id));
                            self.player.refresh_tracks_and_chapters();
                            self.set_popup(ActivePopup::None);
                        }
                    }
                }
            }
            _ => unreachable!(),
        }
    }

    fn render_stats_overlay(&self, ctx: &egui::Context) {
        let s = &self.player.state;
        Area::new(Id::new("stats_overlay"))
            .order(Order::Foreground)
            .fixed_pos(Pos2::new(20.0, 68.0))
            .show(ctx, |ui| {
                Frame::NONE
                    .fill(Color32::from_rgba_premultiplied(10, 13, 20, 222))
                    .stroke(Stroke::new(1.0_f32, GLASS_BORDER))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::symmetric(12, 9))
                    .show(ui, |ui| {
                        let hw = if s.hwdec_current.is_empty() || s.hwdec_current == "no" {
                            "SW (CPU)".to_string()
                        } else {
                            format!("HW ({})", s.hwdec_current)
                        };
                        ui.label(
                            RichText::new(format!(
                                "{}×{} @ {:.1} fps",
                                s.video_width, s.video_height, s.fps
                            ))
                            .size(12.0)
                            .monospace()
                            .color(TEXT_PRIMARY),
                        );
                        ui.label(
                            RichText::new(format!(
                                "Video: {}  ·  Audio: {}",
                                if s.video_codec.is_empty() {
                                    "—"
                                } else {
                                    &s.video_codec
                                },
                                if s.audio_codec.is_empty() {
                                    "—"
                                } else {
                                    &s.audio_codec
                                },
                            ))
                            .size(11.5)
                            .monospace()
                            .color(TEXT_SECONDARY),
                        );
                        ui.label(
                            RichText::new(format!(
                                "Decode: {hw}  ·  Cache: +{:.0}s",
                                (s.cache_end - s.time_pos).max(0.0)
                            ))
                            .size(11.5)
                            .monospace()
                            .color(if hw.starts_with("HW") {
                                SUCCESS
                            } else {
                                SPONSOR_AMBER
                            }),
                        );
                    });
            });
    }

    fn render_toast(&mut self, ctx: &egui::Context) {
        let Some(ref toast) = self.toast else {
            return;
        };
        let elapsed = toast.created.elapsed();
        if elapsed >= toast.duration {
            self.toast = None;
            return;
        }
        let enter_t = ease_out_cubic((elapsed.as_secs_f32() / 0.18).clamp(0.0, 1.0));
        let remain = (toast.duration - elapsed).as_secs_f32();
        let exit_t = (remain / 0.35).clamp(0.0, 1.0);
        let alpha = enter_t.min(exit_t);
        let slide_y = -10.0 * (1.0 - enter_t);
        let text = toast.text.clone();

        let (align, offset) = if self.show_home {
            (Align2::CENTER_BOTTOM, -18. - slide_y)
        } else {
            (Align2::CENTER_TOP, 72. + slide_y)
        };
        Area::new(Id::new("osd_toast"))
            .order(Order::Tooltip)
            .anchor(align, Vec2::new(0.0, offset))
            .interactable(false)
            .show(ctx, |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                Frame::NONE
                    .fill(with_alpha(
                        Color32::from_rgb(10, 13, 20),
                        (232.0 * alpha) as u8,
                    ))
                    .stroke(Stroke::new(
                        1.0_f32,
                        with_alpha(ACCENT_SOFT, (40.0 * alpha) as u8),
                    ))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::symmetric(14, 7))
                    .show(ui, |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(text)
                                    .size(13.0)
                                    .color(with_alpha(TEXT_PRIMARY, (250.0 * alpha) as u8)),
                            )
                            .extend(),
                        );
                    });
            });
        ctx.request_repaint_after(Duration::from_millis(16));
    }
}

impl eframe::App for LuminaApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.popup_interacted_this_frame = false;
        self.drawer_interacted_this_frame = false;

        ctx.request_repaint_after(Duration::from_millis(250));
        self.update_pointer_activity(ctx);
        self.process_inbox(ctx);
        self.covers.poll(ctx, &mut self.storage);
        self.handle_shortcuts(ctx);
        self.poll_pending_resolve();
        self.handle_mpris();
        if let Some(rx) = &self.sponsor_rx {
            match rx.try_recv() {
                Ok(ranges) => {
                    self.player.state.sponsors = ranges;
                    self.sponsor_rx = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => self.sponsor_rx = None,
                _ => (),
            }
        }
        if let Some(start) = self.player.poll(self.storage.config.sponsorblock) {
            self.undo = Some((start, Instant::now()));
        }
        self.update_startup(ctx);
        if self.current_url.is_some()
            && self.pending_resolve.is_none()
            && self.player.state.eof_reached
            && !self.player.state.is_loading
            && self.undo.is_none()
            && let Some(next) = self.storage.queue.pop_front()
        {
            self.storage.save();
            self.play_url(next, None);
        }
        if self.fullscreen && self.show_home {
            self.toggle_fullscreen(ctx);
        }
        self.sync_mini(ctx);
        if !self.show_home && self.last_history_save.elapsed() >= Duration::from_secs(5) {
            self.save_current_progress();
            self.last_history_save = Instant::now();
        }

        let win_title = if !self.show_home && !self.player.state.media_title.is_empty() {
            format!("{} — Lumina", self.player.state.media_title)
        } else {
            "Lumina".to_string()
        };
        ctx.send_viewport_cmd(ViewportCommand::Title(win_title));

        if self.show_home
            || (self.player.state.is_idle
                && !self.player.state.is_loading
                && self.pending_resolve.is_none())
        {
            self.render_home_screen(ctx);
        } else {
            self.render_video_view(ctx);
        }

        self.render_drawer(ctx);
        self.render_popups(ctx);
        self.render_toast(ctx);
        self.skip_notice(ctx);

        // Dismiss open popups / drawers when clicking anywhere outside them
        self.handle_click_outside_dismiss(ctx);
        if self.active_popup != ActivePopup::Settings {
            panels::dismiss_choices(ctx);
        }

        if !self.show_home
            && (!self.player.state.is_paused
                || self.player.state.is_loading
                || self.pending_resolve.is_some())
        {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        self.save_current_progress();
        self.storage.config.volume = self.player.state.volume;
        self.storage.prune();
        self.storage.save();
        self.player.shutdown(gl);
    }
}

fn glass_popup_frame(alpha: f32) -> Frame {
    Frame::NONE
        .fill(with_alpha(
            Color32::from_rgb(11, 14, 21),
            (246.0 * alpha) as u8,
        ))
        .stroke(Stroke::new(
            1.0_f32,
            with_alpha(ACCENT_SOFT, (28.0 * alpha) as u8),
        ))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(12))
}

fn pill_button(ui: &mut Ui, label: &str, active: bool, alpha: f32) -> egui::Response {
    let fill = if active {
        with_alpha(ACCENT, (48.0 * alpha) as u8)
    } else {
        with_alpha(ACCENT_SOFT, (12.0 * alpha) as u8)
    };
    let stroke = if active {
        Stroke::new(1.0_f32, with_alpha(ACCENT, (150.0 * alpha) as u8))
    } else {
        Stroke::new(1.0_f32, with_alpha(ACCENT_SOFT, (22.0 * alpha) as u8))
    };
    let text_col = if active {
        with_alpha(Color32::WHITE, (255.0 * alpha) as u8)
    } else {
        with_alpha(TEXT_PRIMARY, (235.0 * alpha) as u8)
    };

    let resp = ui.add(
        egui::Button::new(RichText::new(label).size(11.5).color(text_col))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(8))
            .min_size(Vec2::new(0.0, 26.0)),
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

/// Custom menu row with crisp SVG Check icon (zero missing Unicode bullet tofu!).
fn menu_row(ui: &mut Ui, label: &str, selected: bool, alpha: f32) -> egui::Response {
    let desired = Vec2::new(
        ui.available_width(),
        if ui.ctx().screen_rect().height() < 460. {
            25.
        } else {
            30.
        },
    );
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let hov = ease_out_cubic(
        ui.ctx()
            .animate_bool_with_time(resp.id, resp.hovered(), 0.14),
    );

    if selected || hov > 0.02 {
        let fill = if selected {
            with_alpha(ACCENT, ((34.0 + hov * 14.0) * alpha) as u8)
        } else {
            with_alpha(ACCENT_SOFT, (18.0 * hov * alpha) as u8)
        };
        ui.painter().rect_filled(rect, CornerRadius::same(8), fill);
    }

    if selected {
        let check_rect = Rect::from_center_size(
            Pos2::new(rect.min.x + 14.0, rect.center().y),
            Vec2::splat(13.0),
        );
        SvgIcon::Check
            .image(13.0, with_alpha(ACCENT_SOFT, (255.0 * alpha) as u8))
            .paint_at(ui, check_rect);
    }

    let text_color = with_alpha(
        if selected {
            ACCENT_SOFT
        } else {
            lerp_color(TEXT_PRIMARY, Color32::WHITE, hov)
        },
        (255.0 * alpha) as u8,
    );
    home::title(
        ui.painter(),
        rect.left_center() + Vec2::new(27., 0.),
        label,
        rect.width() - 32.,
        13.,
        "medium",
        text_color,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

fn paint_vertical_scrim(
    painter: &egui::Painter,
    rect: Rect,
    from_top: bool,
    height: f32,
    alpha: f32,
) {
    // Shared vertices interpolate opacity between samples of the quadratic falloff.
    let mut mesh = egui::Mesh::default();
    const STEPS: u32 = 16;
    for i in 0..=STEPS {
        let t = i as f32 / STEPS as f32;
        let y = if from_top {
            rect.top() + height * t
        } else {
            rect.bottom() - height * t
        };
        let opacity = (165.0 * alpha * (1.0 - t).powi(2)).round() as u8;
        let color = Color32::from_rgba_unmultiplied(4, 6, 10, opacity);
        mesh.colored_vertex(Pos2::new(rect.left(), y), color);
        mesh.colored_vertex(Pos2::new(rect.right(), y), color);
        if i > 0 {
            let n = 2 * i;
            mesh.add_triangle(n - 2, n - 1, n);
            mesh.add_triangle(n, n - 1, n + 1);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

#[cfg(test)]
mod startup_tests {
    use super::*;
    #[test]
    fn one_delayed_retry_per_open() {
        let mut s = Startup {
            position: Some(73.),
            retry_at: None,
            retried: false,
        };
        let t = Instant::now();
        assert!(s.schedule(t));
        assert!(!s.schedule(t));
        assert!(!s.due(t + Duration::from_secs(1)));
        assert!(s.due(t + Duration::from_secs(2)));
        assert!(!s.due(t + Duration::from_secs(3)));
        assert!(!s.schedule(t));
        assert_eq!(s.position, Some(73.));
    }
}
