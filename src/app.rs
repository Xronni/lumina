use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui_glow;
use egui::{
    Align, Align2, Area, CentralPanel, Color32, CornerRadius, CursorIcon, Frame, Id, Key, Layout,
    Margin, Order, PaintCallback, Pos2, Rect, RichText, ScrollArea, Sense, SidePanel, Stroke,
    StrokeKind, TextEdit, Ui, Vec2, ViewportCommand, WindowLevel,
};

use crate::icons::SvgIcon;
use crate::mpris::{MprisCommand, MprisController, MprisSnapshot};
use crate::player::MpvPlayer;
use crate::storage::{AppStorage, BrowserCookieSource, Language, QualityPreset};
use crate::theme::{
    self, ACCENT, ACCENT_SOFT, BG_SIDEBAR, BG_VOID, DANGER, GLASS_BG, GLASS_BORDER, SPONSOR_AMBER,
    SUCCESS, SURFACE_CARD, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, cinematic_seekbar,
    ease_out_cubic, lerp_color, svg_icon_button, toggle_switch_row, volume_slider, with_alpha,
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
}

#[derive(Debug, Clone)]
struct QueueItem {
    url: String,
    service: String,
}

struct PendingResolve {
    rx: Receiver<Result<ResolvedStream, String>>,
    start_seconds: Option<f64>,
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
    queue: VecDeque<QueueItem>,
    pending_resolve: Option<PendingResolve>,

    // UI state
    show_home: bool,
    sidebar_open: bool,
    fullscreen: bool,
    always_on_top: bool,
    show_stats: bool,
    drawer_open: bool,
    drawer_tab: DrawerTab,
    active_popup: ActivePopup,
    last_rendered_popup: ActivePopup,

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
    pub fn new(cc: &eframe::CreationContext<'_>, initial_url: Option<String>) -> Self {
        theme::configure_fonts_and_style(&cc.egui_ctx);

        let storage = AppStorage::load();
        let ytdl_path = find_yt_dlp();

        let player = MpvPlayer::new(
            ytdl_path,
            storage.config.quality,
            storage.config.cookies,
            storage.config.sponsorblock,
            storage.config.hwdec,
            storage.config.low_vram,
            storage.config.volume,
        )
        .expect("Failed to initialize libmpv");

        let mut app = Self {
            player,
            mpris: MprisController::start(),
            storage,
            url_input: String::new(),
            queue_input: String::new(),
            current_url: None,
            queue: VecDeque::new(),
            pending_resolve: None,
            show_home: true,
            sidebar_open: true,
            fullscreen: false,
            always_on_top: false,
            show_stats: false,
            drawer_open: false,
            drawer_tab: DrawerTab::Queue,
            active_popup: ActivePopup::None,
            last_rendered_popup: ActivePopup::None,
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
        };

        if let Some(url) = initial_url
            && let Some(clean) = sanitize_input_url(&url)
        {
            app.play_url(clean, None);
        }

        app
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
            self.last_rendered_popup = next;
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
        if let Some(t) = tab {
            self.drawer_tab = t;
        }
        self.drawer_open = !self.drawer_open;
        self.drawer_interacted_this_frame = true;
    }

    fn play_url(&mut self, url: String, explicit_start: Option<f64>) {
        self.save_current_progress();

        let resume = explicit_start.or_else(|| self.storage.find_resume_pos(&url));
        let (service, _) = detect_service(&url);

        self.current_url = Some(url.clone());
        self.show_home = false;
        self.set_popup(ActivePopup::None);
        self.drawer_open = false;
        self.last_activity = Instant::now();
        self.player.state.last_error = None;
        self.player.state.is_loading = true;
        self.player.state.is_idle = false;

        if is_ok_ru(&url) {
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
            self.show_toast(self.t("OK.ru · Resolving stream...", "OK.ru · Извлечение потока..."));
            return;
        }

        self.pending_resolve = None;
        self.player.apply_ytdl_options(
            self.storage.config.quality,
            self.storage.config.cookies,
            self.storage.config.sponsorblock,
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
                self.show_home = true;
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.pending_resolve = None;
                self.player.state.is_loading = false;
            }
        }
    }

    fn paste_and_play(&mut self) {
        match arboard::Clipboard::new().and_then(|mut cb| cb.get_text()) {
            Ok(text) => {
                if let Some(url) = sanitize_input_url(&text) {
                    self.url_input = url.clone();
                    self.play_url(url, None);
                } else {
                    self.show_toast(self.t("Clipboard is empty", "Буфер обмена пуст"));
                }
            }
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
        self.player.apply_ytdl_options(
            self.storage.config.quality,
            self.storage.config.cookies,
            self.storage.config.sponsorblock,
        );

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
        self.current_url = None;
        self.player.stop();
        self.show_home = true;
        self.drawer_open = false;
        self.set_popup(ActivePopup::None);
    }

    fn save_current_progress(&mut self) {
        if let Some(url) = self.current_url.clone()
            && !self.player.state.is_idle
            && self.player.state.time_pos > 1.0
        {
            let (service, _) = detect_service(&url);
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

    fn toggle_always_on_top(&mut self, ctx: &egui::Context) {
        self.always_on_top = !self.always_on_top;
        let level = if self.always_on_top {
            WindowLevel::AlwaysOnTop
        } else {
            WindowLevel::Normal
        };
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(level));
        self.show_toast(if self.always_on_top {
            self.t("Always on top: On", "Поверх всех окон: Вкл")
        } else {
            self.t("Always on top: Off", "Поверх всех окон: Выкл")
        });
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
            for extra in dropped.iter().skip(1) {
                if is_sub(extra) {
                    continue;
                }
                let (svc, _) = detect_service(extra);
                self.queue.push_back(QueueItem {
                    url: extra.clone(),
                    service: svc.into(),
                });
            }
            self.play_url(first.clone(), None);
            return;
        }

        let text_focused = ctx.wants_keyboard_input();

        if !text_focused && ctx.input(|i| i.modifiers.command && i.key_pressed(Key::V)) {
            self.paste_and_play();
            return;
        }

        if text_focused {
            return;
        }

        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.active_popup != ActivePopup::None {
                self.set_popup(ActivePopup::None);
            } else if self.drawer_open {
                self.drawer_open = false;
            } else if self.fullscreen {
                self.toggle_fullscreen(ctx);
            }
        }

        if self.show_home {
            return;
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

        if ctx.input(|i| i.key_pressed(Key::F)) {
            self.toggle_fullscreen(ctx);
        }

        if ctx.input(|i| i.key_pressed(Key::I)) {
            self.show_stats = !self.show_stats;
        }

        if ctx.input(|i| i.key_pressed(Key::P)) {
            self.toggle_always_on_top(ctx);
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
            if i.pointer.any_released() {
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
                    if let Some(next) = self.queue.pop_front() {
                        self.play_url(next.url, None);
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

    fn render_home_screen(&mut self, ctx: &egui::Context) {
        let sidebar_raw =
            ctx.animate_bool_with_time(Id::new("sidebar_slide"), self.sidebar_open, 0.22);
        let sidebar_t = ease_out_cubic(sidebar_raw);
        let sidebar_w = 244.0 * sidebar_t;

        if sidebar_w > 6.0 {
            SidePanel::left("antigravity_sidebar")
                .resizable(false)
                .exact_width(sidebar_w)
                .frame(
                    Frame::NONE
                        .fill(BG_SIDEBAR)
                        .stroke(Stroke::new(
                            1.0_f32,
                            with_alpha(ACCENT_SOFT, (16.0 * sidebar_t) as u8),
                        ))
                        .inner_margin(Margin::symmetric(12, 14)),
                )
                .show(ctx, |ui| {
                    ui.set_clip_rect(ui.max_rect());
                    if sidebar_t < 0.25 {
                        return;
                    }

                    let paste_lbl = self.t("Paste URL", "Вставить ссылку");
                    if sidebar_primary_button(ui, SvgIcon::Plus, paste_lbl, sidebar_t).clicked() {
                        self.paste_and_play();
                    }

                    ui.add_space(6.0);

                    let q_word = self.t("Queue", "Очередь");
                    let q_text = if self.queue.is_empty() {
                        q_word.to_string()
                    } else {
                        format!("{q_word} ({})", self.queue.len())
                    };
                    if sidebar_nav_row(ui, SvgIcon::Queue, &q_text, self.drawer_open, sidebar_t)
                        .clicked()
                    {
                        self.toggle_drawer(Some(DrawerTab::Queue));
                    }

                    if self.current_url.is_some() && !self.player.state.is_idle {
                        let np = self.t("Now Playing", "Сейчас играет");
                        if sidebar_nav_row(ui, SvgIcon::Play, np, true, sidebar_t).clicked() {
                            self.show_home = false;
                        }
                    }

                    ui.add_space(18.0);
                    ui.label(
                        RichText::new(self.t("Recent", "Недавние"))
                            .size(11.0)
                            .color(with_alpha(TEXT_MUTED, (255.0 * sidebar_t) as u8)),
                    );
                    ui.add_space(6.0);

                    let bottom_bar_h = 44.0;
                    let list_h = (ui.available_height() - bottom_bar_h).max(60.0);
                    let mut to_play: Option<String> = None;
                    let mut to_remove: Option<String> = None;

                    ScrollArea::vertical().max_height(list_h).show(ui, |ui| {
                        if self.storage.history.is_empty() {
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(self.t("No recent videos", "Пока пусто"))
                                    .size(12.0)
                                    .color(with_alpha(TEXT_MUTED, (200.0 * sidebar_t) as u8)),
                            );
                        } else {
                            let entries = self.storage.history.clone();
                            let rmb_hint = self.t("Right-click to remove", "ПКМ — удалить");
                            for entry in entries {
                                let (svc, _) = detect_service(&entry.url);
                                let dur_hint = if entry.duration > 1.0 {
                                    format_time(entry.duration)
                                } else {
                                    svc.to_string()
                                };
                                let progress = if entry.duration > 1.0 {
                                    (entry.last_pos / entry.duration).clamp(0.0, 1.0) as f32
                                } else {
                                    0.0
                                };
                                let clean_title = clean_display_text(&entry.title);
                                let row = sidebar_history_row(
                                    ui,
                                    &clean_title,
                                    &dur_hint,
                                    progress,
                                    sidebar_t,
                                );
                                if row.clicked() {
                                    to_play = Some(entry.url.clone());
                                }
                                if row.secondary_clicked() {
                                    to_remove = Some(entry.url.clone());
                                }
                                row.on_hover_text(format!("{}\n{} · {}", clean_title, svc, rmb_hint));
                            }
                        }
                    });

                    if let Some(u) = to_play {
                        self.play_url(u, None);
                    }
                    if let Some(u) = to_remove {
                        self.storage.remove_history(&u);
                    }

                    ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                        ui.add_space(2.0);
                        let settings_lbl = self.t("Settings", "Настройки");
                        if sidebar_nav_row(
                            ui,
                            SvgIcon::Settings,
                            settings_lbl,
                            self.active_popup == ActivePopup::Settings,
                            sidebar_t,
                        )
                        .clicked()
                        {
                            self.toggle_popup(ActivePopup::Settings);
                        }
                    });
                });
        }

        CentralPanel::default()
            .frame(Frame::NONE.fill(BG_VOID))
            .show(ctx, |ui| {
                let rect = ui.max_rect();

                Area::new(Id::new("sidebar_toggle_area"))
                    .fixed_pos(Pos2::new(rect.min.x + 14.0, rect.min.y + 14.0))
                    .show(ctx, |ui| {
                        let tip = self.t("Toggle sidebar", "Боковая панель");
                        if svg_icon_button(ui, SvgIcon::Sidebar, 32.0, 16.0, false, 0.72, tip)
                            .clicked()
                        {
                            self.sidebar_open = !self.sidebar_open;
                        }
                    });

                let composer_w = (rect.width() - 64.0).clamp(360.0, 620.0);
                let center_x = rect.center().x;
                let block_top = (rect.center().y - 108.0).max(rect.min.y + 64.0);

                Area::new(Id::new("home_center_block"))
                    .fixed_pos(Pos2::new(center_x - composer_w * 0.5, block_top))
                    .show(ctx, |ui| {
                        ui.set_width(composer_w);

                        ui.vertical_centered(|ui| {
                            ui.label(RichText::new("Lumina").size(26.0).color(TEXT_PRIMARY));
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(format!(
                                    "v{}  ·  {}",
                                    env!("CARGO_PKG_VERSION"),
                                    self.t(
                                        "YouTube · OK.ru · VK · Twitch · Rutube · Local files",
                                        "YouTube · OK.ru · VK · Twitch · Rutube · Локальные файлы",
                                    )
                                ))
                                .size(12.5)
                                .color(TEXT_MUTED),
                            );
                        });

                        ui.add_space(24.0);

                        let focused = ui.ctx().memory(|m| m.has_focus(Id::new("composer_input")));
                        let focus_t = ease_out_cubic(ui.ctx().animate_bool_with_time(
                            Id::new("composer_focus"),
                            focused,
                            0.20,
                        ));

                        let border_col = lerp_color(
                            Color32::from_rgba_unmultiplied(148, 197, 255, 24),
                            Color32::from_rgba_unmultiplied(56, 189, 248, 125),
                            focus_t,
                        );

                        Frame::NONE
                            .fill(SURFACE_CARD)
                            .stroke(Stroke::new(1.0_f32, border_col))
                            .corner_radius(CornerRadius::same(18))
                            .inner_margin(Margin::symmetric(16, 12))
                            .show(ui, |ui| {
                                ui.set_width(composer_w - 32.0);

                                // Top subtle meta strip inside composer (using crisp SVG chevron!)
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;

                                    let q_lbl = self.storage.config.quality.label(self.lang());
                                    if subtle_meta_chip_chevron(
                                        ui,
                                        q_lbl,
                                        self.active_popup == ActivePopup::Quality,
                                    )
                                    .clicked()
                                    {
                                        self.toggle_popup(ActivePopup::Quality);
                                    }

                                    let sb = self.storage.config.sponsorblock;
                                    let sb_lbl = if sb {
                                        "SponsorBlock"
                                    } else {
                                        self.t("SponsorBlock: Off", "SponsorBlock: Выкл")
                                    };
                                    if subtle_meta_chip(ui, sb_lbl, sb).clicked() {
                                        self.storage.config.sponsorblock = !sb;
                                        self.storage.save();
                                    }

                                    if self.storage.config.cookies != BrowserCookieSource::None {
                                        ui.label(
                                            RichText::new(format!(
                                                "Cookies: {}",
                                                self.storage.config.cookies.label(self.lang())
                                            ))
                                            .size(11.5)
                                            .color(ACCENT_SOFT),
                                        );
                                    }
                                });

                                ui.add_space(8.0);

                                let hint = self.t(
                                    "Paste any video URL or drop a file...",
                                    "Вставьте ссылку на видео или перетащите файл...",
                                );
                                let edit = TextEdit::singleline(&mut self.url_input)
                                    .id(Id::new("composer_input"))
                                    .hint_text(RichText::new(hint).color(TEXT_MUTED))
                                    .font(egui::FontId::proportional(14.5))
                                    .frame(false)
                                    .desired_width(composer_w - 40.0);
                                let resp = ui.add(edit);
                                let enter =
                                    resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));

                                ui.add_space(10.0);

                                // Bottom action strip — pixel-centered horizontally!
                                let mut submit_clicked = false;
                                ui.allocate_ui_with_layout(
                                    Vec2::new(composer_w - 32.0, 30.0),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        let paste_tip = self.t(
                                            "Paste from clipboard & play (Ctrl+V)",
                                            "Вставить из буфера и открыть (Ctrl+V)",
                                        );
                                        if svg_icon_button(
                                            ui,
                                            SvgIcon::Clipboard,
                                            28.0,
                                            15.0,
                                            false,
                                            0.85,
                                            paste_tip,
                                        )
                                        .clicked()
                                        {
                                            self.paste_and_play();
                                        }

                                        ui.label(
                                            RichText::new(self.t(
                                                "Ctrl+V — instant play",
                                                "Ctrl+V — мгновенный запуск",
                                            ))
                                            .size(12.0)
                                            .color(TEXT_MUTED),
                                        );

                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            let has_text = !self.url_input.trim().is_empty();
                                            let (btn_rect, btn_resp) = ui.allocate_exact_size(
                                                Vec2::splat(30.0),
                                                Sense::click(),
                                            );
                                            let hov = ease_out_cubic(
                                                ui.ctx().animate_bool_with_time(
                                                    btn_resp.id,
                                                    btn_resp.hovered(),
                                                    0.15,
                                                ),
                                            );
                                            let fill = if has_text {
                                                lerp_color(ACCENT, ACCENT_SOFT, hov)
                                            } else {
                                                lerp_color(
                                                    with_alpha(ACCENT_SOFT, 38),
                                                    with_alpha(ACCENT_SOFT, 85),
                                                    hov,
                                                )
                                            };
                                            let r = 14.5 + hov * 0.8;
                                            ui.painter().circle_filled(btn_rect.center(), r, fill);
                                            let icon_rect = Rect::from_center_size(
                                                btn_rect.center(),
                                                Vec2::splat(14.5),
                                            );
                                            SvgIcon::ArrowUp
                                                .image(14.5, Color32::WHITE)
                                                .paint_at(ui, icon_rect);
                                            if btn_resp.hovered() {
                                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                            }
                                            if btn_resp.clicked() {
                                                submit_clicked = true;
                                            }
                                        });
                                    },
                                );

                                if submit_clicked || enter {
                                    if let Some(clean) = sanitize_input_url(&self.url_input) {
                                        self.play_url(clean, None);
                                    } else {
                                        self.paste_and_play();
                                    }
                                }
                            });

                        if let Some(err) = self.player.state.last_error.clone() {
                            ui.add_space(14.0);
                            Frame::NONE
                                .fill(with_alpha(DANGER, 22))
                                .stroke(Stroke::new(1.0_f32, with_alpha(DANGER, 90)))
                                .corner_radius(CornerRadius::same(12))
                                .inner_margin(Margin::symmetric(14, 9))
                                .show(ui, |ui| {
                                    ui.set_width(composer_w - 28.0);
                                    ui.label(
                                        RichText::new(err)
                                            .size(12.0)
                                            .color(Color32::from_rgb(254, 202, 202)),
                                    );
                                });
                        }
                    });
            });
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
                        .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 24.0 - 8.0 * (1.0 - hold_t)))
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
                                            RichText::new(pill_text).size(13.0).color(
                                                with_alpha(ACCENT_SOFT, (255.0 * hold_t) as u8),
                                            ),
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
                    let msg = if self.pending_resolve.is_some() {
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
                                        ui.add(egui::Label::new(
                                            RichText::new(msg).size(13.0).color(TEXT_PRIMARY),
                                        ).extend());
                                    });
                                });
                        });
                }
            });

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
                        .stroke(Stroke::new(1.0_f32, with_alpha(ACCENT_SOFT, (28.0 * t) as u8)))
                        .corner_radius(CornerRadius::same(14))
                        .inner_margin(Margin::symmetric(8, 5))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let minimize = self.t("Minimize video", "Свернуть видео");
                                if svg_icon_button(
                                    ui, SvgIcon::Minimize, 30.0, 16.0, false, t, minimize,
                                )
                                .clicked()
                                {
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
                                    let (svc, color) = detect_service(url);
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
                                let title_width = (screen.right() - pad - 190.0 - ui.cursor().left())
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
                            .stroke(Stroke::new(1.0_f32, with_alpha(ACCENT_SOFT, (28.0 * t) as u8)))
                            .corner_radius(CornerRadius::same(14))
                            .inner_margin(Margin::symmetric(6, 5))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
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

                                    let st_tip = self.t("Stream Stats (I)", "Статистика потока (I)");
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

        Area::new(Id::new("bottom_dock"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -20.0 + slide_y))
            .show(ctx, |ui| {
                Frame::NONE
                    .fill(with_alpha(Color32::from_rgb(10, 13, 20), (222.0 * t) as u8))
                    .stroke(Stroke::new(1.0_f32, with_alpha(ACCENT_SOFT, (30.0 * t) as u8)))
                    .corner_radius(CornerRadius::same(18))
                    .inner_margin(Margin::symmetric(16, 10))
                    .show(ui, |ui| {
                        ui.set_width(dock_w - 32.0);

                        if let Some(target) = cinematic_seekbar(
                            ui,
                            self.player.state.time_pos,
                            self.player.state.duration,
                            self.player.state.cache_end,
                            &self.player.state.chapters,
                            t,
                        ) {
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
                            let pp_tip = self.t("Play / Pause (Space)", "Пауза / Воспроизведение (Space)");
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
                            if let Some(v) = volume_slider(
                                ui,
                                self.player.state.volume,
                                self.player.state.muted,
                                t,
                            ) {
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

                                let pin_tip = self.t("Always on top (P)", "Поверх всех окон (P)");
                                if svg_icon_button(
                                    ui,
                                    SvgIcon::Pin,
                                    30.0,
                                    16.0,
                                    self.always_on_top,
                                    t,
                                    pin_tip,
                                )
                                .clicked()
                                {
                                    self.toggle_always_on_top(ctx);
                                }

                                // Always show CC / Subtitles & Audio tracks button
                                let sub_enabled =
                                    self.player.state.sub_tracks.iter().any(|tr| tr.selected);
                                let tr_active =
                                    self.active_popup == ActivePopup::Tracks || sub_enabled;
                                let tr_lbl = if self.player.state.audio_tracks.len() > 1 {
                                    self.t("CC / Audio", "CC / Аудио")
                                } else {
                                    "CC"
                                };
                                if pill_button(ui, tr_lbl, tr_active, t).clicked() {
                                    self.player.refresh_tracks_and_chapters();
                                    self.toggle_popup(ActivePopup::Tracks);
                                }

                                let q_label = if self.player.state.video_height > 0 {
                                    format!("{}p", self.player.state.video_height)
                                } else {
                                    self.storage.config.quality.label(self.lang()).to_string()
                                };
                                let q_active = self.active_popup == ActivePopup::Quality;
                                if pill_button(ui, &q_label, q_active, t).clicked() {
                                    self.toggle_popup(ActivePopup::Quality);
                                }

                                let sp_label = if (self.player.state.speed - 1.0).abs() < 0.01 {
                                    "1x".to_string()
                                } else {
                                    let s = format!("{:.2}", self.player.state.speed);
                                    format!("{}x", s.trim_end_matches('0').trim_end_matches('.'))
                                };
                                let sp_active = self.active_popup == ActivePopup::Speed;
                                if pill_button(ui, &sp_label, sp_active, t).clicked() {
                                    self.toggle_popup(ActivePopup::Speed);
                                }
                            });
                        });
                    });
            });
    }

    fn render_popups(&mut self, ctx: &egui::Context) {
        let popup_open = self.active_popup != ActivePopup::None;
        let popup_t = ease_out_cubic(ctx.animate_bool_with_time(
            Id::new("popup_anim"),
            popup_open,
            0.16,
        ));
        if popup_t < 0.02 {
            self.popup_rect = None;
            return;
        }
        let which = if popup_open {
            self.active_popup
        } else {
            self.last_rendered_popup
        };
        let slide = 10.0 * (1.0 - popup_t);
        let lang = self.lang();

        let area_resp = match which {
            ActivePopup::None => None,
            ActivePopup::Quality => {
                let (align, offset) = if self.show_home {
                    (Align2::CENTER_CENTER, Vec2::new(-140.0, 96.0 + slide))
                } else {
                    (Align2::RIGHT_BOTTOM, Vec2::new(-32.0, -108.0 + slide))
                };
                Some(
                    Area::new(Id::new("quality_popup"))
                        .order(Order::Tooltip)
                        .anchor(align, offset)
                        .show(ctx, |ui| {
                            glass_popup_frame(popup_t).show(ui, |ui| {
                                ui.set_width(206.0);
                                ui.label(
                                    RichText::new(self.t("Video Quality", "Качество видео"))
                                        .size(12.0)
                                        .color(with_alpha(TEXT_SECONDARY, (255.0 * popup_t) as u8)),
                                );
                                ui.add_space(6.0);
                                for preset in QualityPreset::ALL {
                                    let selected = self.storage.config.quality == preset;
                                    if menu_row(ui, preset.long_label(lang), selected, popup_t)
                                        .clicked()
                                    {
                                        self.set_popup(ActivePopup::None);
                                        self.switch_quality(preset);
                                    }
                                }
                            });
                        }),
                )
            }
            ActivePopup::Speed => Some(
                Area::new(Id::new("speed_popup"))
                    .order(Order::Tooltip)
                    .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-100.0, -108.0 + slide))
                    .show(ctx, |ui| {
                        glass_popup_frame(popup_t).show(ui, |ui| {
                            ui.set_width(148.0);
                            ui.label(
                                RichText::new(self.t("Playback Speed", "Скорость"))
                                    .size(12.0)
                                    .color(with_alpha(TEXT_SECONDARY, (255.0 * popup_t) as u8)),
                            );
                            ui.add_space(6.0);
                            for speed in [0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0] {
                                let selected = (self.player.state.speed - speed).abs() < 0.02;
                                let label = if (speed - 1.0).abs() < 0.01 {
                                    self.t("1.0x (Normal)", "1.0x (Обычная)").to_string()
                                } else {
                                    format!("{speed}x")
                                };
                                if menu_row(ui, &label, selected, popup_t).clicked() {
                                    self.player.set_speed(speed);
                                    self.set_popup(ActivePopup::None);
                                    let lbl = self.t("Speed", "Скорость");
                                    self.show_toast(format!("{lbl} {speed}x"));
                                }
                            }
                        });
                    }),
            ),
            ActivePopup::Tracks => Some(
                Area::new(Id::new("tracks_popup"))
                    .order(Order::Tooltip)
                    .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-64.0, -108.0 + slide))
                    .show(ctx, |ui| {
                        glass_popup_frame(popup_t).show(ui, |ui| {
                            ui.set_width(244.0);
                            if !self.player.state.audio_tracks.is_empty() {
                                ui.label(
                                    RichText::new(self.t("Audio Track", "Аудиодорожка"))
                                        .size(12.0)
                                        .color(with_alpha(TEXT_SECONDARY, (255.0 * popup_t) as u8)),
                                );
                                ui.add_space(4.0);
                                let tracks = self.player.state.audio_tracks.clone();
                                for tr in tracks {
                                    let label = format!(
                                        "#{} {} {}",
                                        tr.id,
                                        if tr.lang.is_empty() { "und" } else { &tr.lang },
                                        if tr.title.is_empty() { &tr.codec } else { &tr.title }
                                    );
                                    if menu_row(ui, &label, tr.selected, popup_t).clicked() {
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
                                    .color(with_alpha(TEXT_SECONDARY, (255.0 * popup_t) as u8)),
                            );
                            ui.add_space(4.0);
                            if self.player.state.sub_tracks.is_empty() {
                                ui.label(
                                    RichText::new(self.t(
                                        "No subtitles in stream — drop an .srt / .vtt file onto the window",
                                        "В потоке нет субтитров — перетащите файл .srt / .vtt в окно",
                                    ))
                                    .size(11.5)
                                    .color(with_alpha(TEXT_MUTED, (255.0 * popup_t) as u8)),
                                );
                            } else {
                                let any_sel =
                                    self.player.state.sub_tracks.iter().any(|t| t.selected);
                                if menu_row(
                                    ui,
                                    self.t("Off", "Выключены"),
                                    !any_sel,
                                    popup_t,
                                )
                                .clicked()
                                {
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
                                    if menu_row(ui, &label, tr.selected, popup_t).clicked() {
                                        self.player.set_sub_track(Some(tr.id));
                                        self.player.refresh_tracks_and_chapters();
                                        self.set_popup(ActivePopup::None);
                                    }
                                }
                            }
                        });
                    }),
            ),
            ActivePopup::Settings => {
                let (align, offset) = if self.show_home {
                    (Align2::LEFT_BOTTOM, Vec2::new(258.0, -18.0 + slide))
                } else {
                    (Align2::RIGHT_TOP, Vec2::new(-22.0, 62.0 - slide))
                };
                Some(
                    Area::new(Id::new("settings_popup"))
                        .order(Order::Tooltip)
                        .anchor(align, offset)
                        .show(ctx, |ui| {
                            glass_popup_frame(popup_t).show(ui, |ui| {
                                ui.set_width(304.0);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(self.t("Settings", "Настройки плеера"))
                                            .size(14.0)
                                            .color(with_alpha(
                                                TEXT_PRIMARY,
                                                (255.0 * popup_t) as u8,
                                            )),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        let close_tip = self.t("Close", "Закрыть");
                                        if svg_icon_button(
                                            ui,
                                            SvgIcon::Close,
                                            24.0,
                                            14.0,
                                            false,
                                            0.8 * popup_t,
                                            close_tip,
                                        )
                                        .clicked()
                                        {
                                            self.set_popup(ActivePopup::None);
                                        }
                                    });
                                });
                                ui.add_space(10.0);

                                // Sleek animated toggle switches
                                let low_vram_lbl = self.t(
                                    "Low VRAM mode (CPU + 30MB cache)",
                                    "Экономия VRAM (CPU + кэш 30МБ)",
                                );
                                if toggle_switch_row(
                                    ui,
                                    low_vram_lbl,
                                    &mut self.storage.config.low_vram,
                                    popup_t,
                                ) {
                                    self.player.apply_performance_mode(
                                        self.storage.config.hwdec,
                                        self.storage.config.low_vram,
                                    );
                                    self.storage.save();
                                }

                                let hw_lbl = self.t(
                                    "Hardware decoding (GPU)",
                                    "Аппаратное декодирование (GPU)",
                                );
                                let mut gpu_active =
                                    self.storage.config.hwdec && !self.storage.config.low_vram;
                                if toggle_switch_row(ui, hw_lbl, &mut gpu_active, popup_t) {
                                    self.storage.config.hwdec = gpu_active;
                                    if gpu_active {
                                        self.storage.config.low_vram = false;
                                    }
                                    self.player.apply_performance_mode(
                                        self.storage.config.hwdec,
                                        self.storage.config.low_vram,
                                    );
                                    self.storage.save();
                                }

                                let sb_lbl = self.t(
                                    "SponsorBlock (auto-skip)",
                                    "SponsorBlock (пропуск интеграций)",
                                );
                                if toggle_switch_row(
                                    ui,
                                    sb_lbl,
                                    &mut self.storage.config.sponsorblock,
                                    popup_t,
                                ) {
                                    self.player.apply_ytdl_options(
                                        self.storage.config.quality,
                                        self.storage.config.cookies,
                                        self.storage.config.sponsorblock,
                                    );
                                    self.storage.save();
                                }

                                let res_lbl = self.t(
                                    "Resume playback",
                                    "Продолжать с места остановки",
                                );
                                if toggle_switch_row(
                                    ui,
                                    res_lbl,
                                    &mut self.storage.config.resume_playback,
                                    popup_t,
                                ) {
                                    self.storage.save();
                                }

                                ui.add_space(12.0);

                                // Language switcher (English default / Russian)
                                ui.label(
                                    RichText::new(self.t("Language", "Язык интерфейса"))
                                        .size(11.5)
                                        .color(with_alpha(TEXT_SECONDARY, (255.0 * popup_t) as u8)),
                                );
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    for l in [Language::En, Language::Ru] {
                                        let sel = self.storage.config.language == l;
                                        if pill_button(ui, l.label(), sel, popup_t).clicked() {
                                            self.storage.config.language = l;
                                            self.storage.save();
                                        }
                                    }
                                });

                                ui.add_space(12.0);
                                ui.label(
                                    RichText::new(self.t(
                                        "Browser Cookies (for VK / age-restricted)",
                                        "Cookies браузера (для VK / 18+ YouTube)",
                                    ))
                                    .size(11.5)
                                    .color(with_alpha(TEXT_SECONDARY, (255.0 * popup_t) as u8)),
                                );
                                ui.add_space(4.0);
                                ui.horizontal_wrapped(|ui| {
                                    for src in BrowserCookieSource::ALL {
                                        let sel = self.storage.config.cookies == src;
                                        if pill_button(ui, src.label(lang), sel, popup_t).clicked()
                                        {
                                            self.storage.config.cookies = src;
                                            self.storage.save();
                                            self.player.apply_ytdl_options(
                                                self.storage.config.quality,
                                                self.storage.config.cookies,
                                                self.storage.config.sponsorblock,
                                            );
                                            self.show_toast(format!(
                                                "Cookies: {}",
                                                src.label(lang)
                                            ));
                                        }
                                    }
                                });

                                ui.add_space(10.0);
                                let ytdl_info = self
                                    .player
                                    .ytdl_path()
                                    .unwrap_or(self.t("not found", "не найден"));
                                ui.label(
                                    RichText::new(format!(
                                        "Lumina v{}  ·  yt-dlp: {ytdl_info}",
                                        env!("CARGO_PKG_VERSION")
                                    ))
                                    .size(10.5)
                                    .monospace()
                                    .color(with_alpha(TEXT_MUTED, (255.0 * popup_t) as u8)),
                                );
                            });
                        }),
                )
            }
        };

        self.popup_rect = area_resp.map(|r| r.response.rect);
    }

    fn render_drawer(&mut self, ctx: &egui::Context) {
        let drawer_t = ease_out_cubic(ctx.animate_bool_with_time(
            Id::new("drawer_slide"),
            self.drawer_open,
            0.20,
        ));
        if drawer_t < 0.02 {
            self.drawer_rect = None;
            return;
        }
        let screen = ctx.screen_rect();
        let drawer_w = 340.0_f32.min(screen.width() - 32.0);
        let slide_x = 28.0 * (1.0 - drawer_t);

        let area_resp = Area::new(Id::new("side_drawer"))
            .order(Order::Foreground)
            .fixed_pos(Pos2::new(screen.max.x - drawer_w - 16.0 + slide_x, 68.0))
            .show(ctx, |ui| {
                Frame::NONE
                    .fill(with_alpha(Color32::from_rgb(11, 14, 21), (244.0 * drawer_t) as u8))
                    .stroke(Stroke::new(1.0_f32, with_alpha(ACCENT_SOFT, (28.0 * drawer_t) as u8)))
                    .corner_radius(CornerRadius::same(16))
                    .inner_margin(Margin::same(14))
                    .show(ui, |ui| {
                        ui.set_width(drawer_w - 28.0);
                        ui.set_max_height((screen.height() - 180.0).max(200.0));

                        ui.horizontal(|ui| {
                            let q_lbl = format!(
                                "{} ({})",
                                self.t("Queue", "Очередь"),
                                self.queue.len()
                            );
                            if pill_button(
                                ui,
                                &q_lbl,
                                self.drawer_tab == DrawerTab::Queue,
                                drawer_t,
                            )
                            .clicked()
                            {
                                self.drawer_tab = DrawerTab::Queue;
                            }
                            if pill_button(
                                ui,
                                self.t("History", "История"),
                                self.drawer_tab == DrawerTab::History,
                                drawer_t,
                            )
                            .clicked()
                            {
                                self.drawer_tab = DrawerTab::History;
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let close_tip = self.t("Close", "Закрыть");
                                if svg_icon_button(
                                    ui,
                                    SvgIcon::Close,
                                    24.0,
                                    14.0,
                                    false,
                                    0.85 * drawer_t,
                                    close_tip,
                                )
                                .clicked()
                                {
                                    self.drawer_open = false;
                                }
                            });
                        });

                        ui.add_space(10.0);

                        match self.drawer_tab {
                            DrawerTab::Queue => {
                                ui.horizontal(|ui| {
                                    let hint = self.t(
                                        "Add URL to queue...",
                                        "Добавить ссылку в очередь...",
                                    );
                                    let resp = ui.add(
                                        TextEdit::singleline(&mut self.queue_input)
                                            .hint_text(hint)
                                            .desired_width(drawer_w - 102.0),
                                    );
                                    let add = ui.button("+").clicked()
                                        || (resp.lost_focus()
                                            && ui.input(|i| i.key_pressed(Key::Enter)));
                                    if add
                                        && let Some(clean) = sanitize_input_url(&self.queue_input)
                                    {
                                        let (svc, _) = detect_service(&clean);
                                        self.queue.push_back(QueueItem {
                                            url: clean,
                                            service: svc.into(),
                                        });
                                        self.queue_input.clear();
                                    }
                                });
                                ui.add_space(8.0);

                                if self.queue.is_empty() {
                                    ui.label(
                                        RichText::new(self.t(
                                            "Queue is empty. Added links will play automatically after the current video.",
                                            "Очередь пуста. Добавьте ссылки — они запустятся автоматически после текущего видео.",
                                        ))
                                        .size(12.0)
                                        .color(TEXT_MUTED),
                                    );
                                } else {
                                    let mut play_idx = None;
                                    let mut del_idx = None;
                                    let rm_tip = self.t("Remove", "Убрать");
                                    ScrollArea::vertical().show(ui, |ui| {
                                        for (idx, item) in self.queue.iter().enumerate() {
                                            Frame::NONE
                                                .fill(SURFACE_CARD)
                                                .corner_radius(CornerRadius::same(10))
                                                .inner_margin(Margin::symmetric(10, 7))
                                                .show(ui, |ui| {
                                                    ui.horizontal(|ui| {
                                                        let short: String =
                                                            item.url.chars().take(30).collect();
                                                        if ui
                                                            .add(
                                                                egui::Label::new(
                                                                    RichText::new(format!(
                                                                        "{} · {short}",
                                                                        item.service
                                                                    ))
                                                                    .size(12.0)
                                                                    .color(TEXT_PRIMARY),
                                                                )
                                                                .sense(Sense::click()),
                                                            )
                                                            .clicked()
                                                        {
                                                            play_idx = Some(idx);
                                                        }
                                                        ui.with_layout(
                                                            Layout::right_to_left(Align::Center),
                                                            |ui| {
                                                                if svg_icon_button(
                                                                    ui,
                                                                    SvgIcon::Close,
                                                                    20.0,
                                                                    12.0,
                                                                    false,
                                                                    0.7 * drawer_t,
                                                                    rm_tip,
                                                                )
                                                                .clicked()
                                                                {
                                                                    del_idx = Some(idx);
                                                                }
                                                            },
                                                        );
                                                    });
                                                });
                                            ui.add_space(4.0);
                                        }
                                    });
                                    if let Some(i) = play_idx
                                        && let Some(item) = self.queue.remove(i)
                                    {
                                        self.play_url(item.url, None);
                                    }
                                    if let Some(i) = del_idx {
                                        self.queue.remove(i);
                                    }
                                }
                            }
                            DrawerTab::History => {
                                let entries = self.storage.history.clone();
                                let mut to_play = None;
                                ScrollArea::vertical().show(ui, |ui| {
                                    for entry in entries {
                                        let (svc, _) = detect_service(&entry.url);
                                        let dur_hint = if entry.duration > 1.0 {
                                            format_time(entry.duration)
                                        } else {
                                            svc.to_string()
                                        };
                                        let prog = if entry.duration > 1.0 {
                                            (entry.last_pos / entry.duration).clamp(0.0, 1.0) as f32
                                        } else {
                                            0.0
                                        };
                                        let clean_title = clean_display_text(&entry.title);
                                        if sidebar_history_row(
                                            ui,
                                            &clean_title,
                                            &dur_hint,
                                            prog,
                                            drawer_t,
                                        )
                                        .clicked()
                                        {
                                            to_play = Some(entry.url);
                                        }
                                    }
                                });
                                if let Some(url) = to_play {
                                    self.drawer_open = false;
                                    self.play_url(url, None);
                                }
                            }
                        }
                    });
            });

        self.drawer_rect = Some(area_resp.response.rect);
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
                                if s.video_codec.is_empty() { "—" } else { &s.video_codec },
                                if s.audio_codec.is_empty() { "—" } else { &s.audio_codec },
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
                            .color(if hw.starts_with("HW") { SUCCESS } else { SPONSOR_AMBER }),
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

        Area::new(Id::new("osd_toast"))
            .order(Order::Tooltip)
            .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 72.0 + slide_y))
            .interactable(false)
            .show(ctx, |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                Frame::NONE
                    .fill(with_alpha(Color32::from_rgb(10, 13, 20), (232.0 * alpha) as u8))
                    .stroke(Stroke::new(1.0_f32, with_alpha(ACCENT_SOFT, (40.0 * alpha) as u8)))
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

        self.update_pointer_activity(ctx);
        self.handle_shortcuts(ctx);
        self.poll_pending_resolve();
        self.handle_mpris();

        if let Some(skip_msg) = self.player.poll(self.storage.config.sponsorblock) {
            self.show_toast(skip_msg);
        }

        if self.current_url.is_some()
            && self.player.state.eof_reached
            && !self.queue.is_empty()
            && let Some(next) = self.queue.pop_front()
        {
            self.play_url(next.url, None);
        }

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

        // Dismiss open popups / drawers when clicking anywhere outside them
        self.handle_click_outside_dismiss(ctx);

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
        self.player.shutdown(gl);
    }
}

fn glass_popup_frame(alpha: f32) -> Frame {
    Frame::NONE
        .fill(with_alpha(Color32::from_rgb(11, 14, 21), (246.0 * alpha) as u8))
        .stroke(Stroke::new(1.0_f32, with_alpha(ACCENT_SOFT, (28.0 * alpha) as u8)))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(12))
}

fn sidebar_primary_button(ui: &mut Ui, icon: SvgIcon, label: &str, alpha: f32) -> egui::Response {
    let desired = Vec2::new(ui.available_width(), 34.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let hov = ease_out_cubic(ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.16));

    let bg = lerp_color(
        Color32::from_rgba_unmultiplied(18, 22, 32, (255.0 * alpha) as u8),
        Color32::from_rgba_unmultiplied(24, 33, 48, (255.0 * alpha) as u8),
        hov,
    );
    ui.painter().rect_filled(rect, CornerRadius::same(10), bg);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(10),
        Stroke::new(
            1.0_f32,
            with_alpha(ACCENT_SOFT, ((22.0 + hov * 42.0) * alpha) as u8),
        ),
        StrokeKind::Inside,
    );

    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.min.x + 18.0, rect.center().y),
        Vec2::splat(14.0),
    );
    icon.image(14.0, with_alpha(ACCENT_SOFT, (255.0 * alpha) as u8))
        .paint_at(ui, icon_rect);

    ui.painter().text(
        Pos2::new(rect.min.x + 34.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(12.5),
        with_alpha(TEXT_PRIMARY, (255.0 * alpha) as u8),
    );

    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

fn sidebar_nav_row(
    ui: &mut Ui,
    icon: SvgIcon,
    label: &str,
    active: bool,
    alpha: f32,
) -> egui::Response {
    let desired = Vec2::new(ui.available_width(), 30.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let hov = ease_out_cubic(ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.15));

    if active || hov > 0.02 {
        let fill = if active {
            with_alpha(ACCENT, (28.0 * alpha) as u8)
        } else {
            with_alpha(ACCENT_SOFT, (16.0 * hov * alpha) as u8)
        };
        ui.painter().rect_filled(rect, CornerRadius::same(8), fill);
    }

    let tint = if active {
        ACCENT_SOFT
    } else {
        lerp_color(TEXT_SECONDARY, TEXT_PRIMARY, hov)
    };
    let tint = with_alpha(tint, (255.0 * alpha) as u8);
    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.min.x + 16.0, rect.center().y),
        Vec2::splat(14.0),
    );
    icon.image(14.0, tint).paint_at(ui, icon_rect);

    ui.painter().text(
        Pos2::new(rect.min.x + 32.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(12.5),
        tint,
    );

    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

fn sidebar_history_row(
    ui: &mut Ui,
    title: &str,
    right_hint: &str,
    progress: f32,
    alpha: f32,
) -> egui::Response {
    let desired = Vec2::new(ui.available_width(), 30.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let hov = ease_out_cubic(ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.15));

    if hov > 0.02 {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(8),
            with_alpha(ACCENT_SOFT, (18.0 * hov * alpha) as u8),
        );
    }

    let short: String = if title.chars().count() > 23 {
        format!("{}…", title.chars().take(22).collect::<String>())
    } else {
        title.to_string()
    };

    let fg = with_alpha(
        lerp_color(TEXT_SECONDARY, TEXT_PRIMARY, hov),
        (255.0 * alpha) as u8,
    );
    ui.painter().text(
        Pos2::new(rect.min.x + 8.0, rect.center().y - 1.0),
        Align2::LEFT_CENTER,
        short,
        egui::FontId::proportional(12.0),
        fg,
    );
    ui.painter().text(
        Pos2::new(rect.max.x - 8.0, rect.center().y - 1.0),
        Align2::RIGHT_CENTER,
        right_hint,
        egui::FontId::proportional(10.5),
        with_alpha(TEXT_MUTED, (255.0 * alpha) as u8),
    );

    if progress > 0.02 {
        let line_w = (rect.width() - 16.0) * progress.clamp(0.0, 1.0);
        let y = rect.max.y - 2.5;
        ui.painter().line_segment(
            [Pos2::new(rect.min.x + 8.0, y), Pos2::new(rect.min.x + 8.0 + line_w, y)],
            Stroke::new(1.5_f32, with_alpha(ACCENT, ((95.0 + hov * 110.0) * alpha) as u8)),
        );
    }

    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

/// Chip with a crisp SVG ChevronDown (no missing Unicode triangle tofu!).
fn subtle_meta_chip_chevron(ui: &mut Ui, label: &str, active: bool) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        egui::FontId::proportional(11.5),
        if active { ACCENT_SOFT } else { TEXT_SECONDARY },
    );
    let desired = Vec2::new(galley.size().x + 30.0, 24.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let hov = ease_out_cubic(ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.14));

    let bg = if active {
        with_alpha(ACCENT, 26)
    } else {
        with_alpha(Color32::WHITE, (8.0 + hov * 12.0) as u8)
    };
    ui.painter().rect_filled(rect, CornerRadius::same(7), bg);

    let text_col = if active {
        ACCENT_SOFT
    } else {
        lerp_color(TEXT_SECONDARY, TEXT_PRIMARY, hov)
    };
    ui.painter().text(
        Pos2::new(rect.min.x + 9.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(11.5),
        text_col,
    );

    let chev_rect = Rect::from_center_size(
        Pos2::new(rect.max.x - 11.0, rect.center().y + 0.5),
        Vec2::splat(11.5),
    );
    SvgIcon::ChevronDown
        .image(11.5, text_col)
        .paint_at(ui, chev_rect);

    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

fn subtle_meta_chip(ui: &mut Ui, label: &str, active: bool) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        egui::FontId::proportional(11.5),
        TEXT_SECONDARY,
    );
    let desired = Vec2::new(galley.size().x + 18.0, 24.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let hov = ease_out_cubic(ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.14));

    let bg = if active {
        with_alpha(ACCENT, (22.0 + hov * 10.0) as u8)
    } else {
        with_alpha(Color32::WHITE, (8.0 + hov * 12.0) as u8)
    };
    ui.painter().rect_filled(rect, CornerRadius::same(7), bg);

    let text_col = if active {
        ACCENT_SOFT
    } else {
        lerp_color(TEXT_SECONDARY, TEXT_PRIMARY, hov)
    };
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(11.5),
        text_col,
    );

    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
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
    let desired = Vec2::new(ui.available_width(), 28.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let hov = ease_out_cubic(ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.14));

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
    ui.painter().text(
        Pos2::new(rect.min.x + 28.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(12.5),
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
