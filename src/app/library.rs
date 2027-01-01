use super::*;
use crate::storage::Bookmark;
use crate::ytdlp::timed_link;
use egui::vec2;
use home::{EDGE, FG, HI, SUB, font};

pub(super) struct PickedVideos {
    files: Vec<String>,
    skipped: bool,
}

const VIDEO_EXTENSIONS: &[&str] = &[
    "mp4", "mkv", "avi", "mov", "webm", "m4v", "mpg", "mpeg", "mpe", "mpv", "ts", "mts", "m2ts",
    "m2v", "mxf", "flv", "f4v", "wmv", "asf", "3gp", "3g2", "ogv", "vob", "divx", "rm", "rmvb",
    "mjpeg", "mjpg", "dv", "h264", "264", "h265", "265", "hevc", "av1", "y4m", "ivf", "wtv", "m2t",
];
fn video_extension(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| VIDEO_EXTENSIONS.iter().any(|e| e.eq_ignore_ascii_case(ext)))
}

fn text_field(ui: &mut Ui, input: &mut String, hint: &str, search: bool, w: f32) -> egui::Response {
    let (r, outer) = ui.allocate_exact_size(vec2(w, 38.), Sense::click());
    let id = ui.next_auto_id().with("edit");
    let active = ui.memory(|m| m.has_focus(id));
    if outer.clicked() {
        ui.memory_mut(|m| m.request_focus(id));
    }
    let p = ui.painter();
    p.rect(
        r,
        10,
        Color32::from_rgb(23, 30, 41),
        Stroke::new(1_f32, if active { HI } else { EDGE }),
        StrokeKind::Inside,
    );
    if search {
        let c = r.left_center() + vec2(18., -1.);
        let st = Stroke::new(1.5_f32, SUB);
        p.circle_stroke(c, 5.5, st);
        p.line_segment([c + vec2(4., 4.), c + vec2(8., 8.)], st);
    }
    let field = Rect::from_min_max(
        r.min + vec2(if search { 36. } else { 12. }, 0.),
        r.max - vec2(12., 0.),
    );
    ui.new_child(egui::UiBuilder::new().max_rect(field)).put(
        field,
        TextEdit::singleline(input)
            .id(id)
            .desired_width(field.width())
            .vertical_align(Align::Center)
            .margin(0.)
            .font(font(14., "body"))
            .text_color(FG)
            .hint_text(RichText::new(hint).font(font(14., "body")).color(SUB))
            .frame(false),
    )
}
impl LuminaApp {
    pub(super) fn process_inbox(&mut self, ctx: &egui::Context) {
        while let Ok(batch) = self.inbox.rx.try_recv() {
            if batch.is_empty() {
                ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
            for cmd in batch {
                if cmd.action == Action::Play {
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                    self.play_url(cmd.url, cmd.start);
                } else {
                    self.submit(&cmd.url, cmd.action);
                }
            }
        }
        if let Some(rx) = &self.picker {
            match rx.try_recv() {
                Ok(PickedVideos { files, skipped }) => {
                    self.picker = None;
                    if !files.is_empty() {
                        self.submit(&files.join("\n"), Action::Play);
                    }
                    if skipped {
                        self.show_toast(self.t(
                            "Skipped files without a readable video track",
                            "Пропущены файлы без доступной видеодорожки",
                        ));
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => self.picker = None,
                _ => (),
            }
        }
    }
    pub(super) fn pick_files(&mut self, ctx: &egui::Context) {
        if self.picker.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.picker = Some(rx);
        let ctx = ctx.clone();
        let title = self.t("Open video", "Открыть видео");
        let label = self.t("Video files", "Видеофайлы");
        std::thread::spawn(move || {
            let extensions = VIDEO_EXTENSIONS
                .iter()
                .flat_map(|ext| [ext.to_string(), ext.to_ascii_uppercase()])
                .collect::<Vec<_>>();
            let selected = rfd::FileDialog::new()
                .set_title(title)
                .add_filter(label, &extensions)
                .pick_files()
                .unwrap_or_default();
            let count = selected.len();
            let files: Vec<_> = selected
                .into_iter()
                .filter(|p| video_extension(p) && p.is_file() && crate::media::has_video_track(p))
                .filter_map(|p| p.into_os_string().into_string().ok())
                .filter(|p| !p.contains(['\n', '\r']))
                .collect();
            let _ = tx.send(PickedVideos {
                skipped: count != files.len(),
                files,
            });
            ctx.request_repaint();
        });
    }
    pub(super) fn submit(&mut self, text: &str, action: Action) {
        let mut urls = text.lines().filter_map(sanitize_input_url);
        let Some(url) = urls.next() else {
            self.show_toast(self.t(
                "Paste a video link or an existing file path",
                "Нужна ссылка на видео или путь к существующему файлу",
            ));
            return;
        };
        match action {
            Action::Play => {
                self.play_url(url, None);
                self.storage.queue.extend(urls);
            }
            Action::Queue => {
                self.storage.queue.push_back(url);
                self.storage.queue.extend(urls);
                self.show_toast(self.t("Added to queue", "Добавлено в очередь"));
            }
            Action::Later => {
                for url in std::iter::once(url).chain(urls) {
                    if !self.storage.later.contains(&url) {
                        self.storage.later.push(url);
                    }
                }
                self.show_toast(self.t("Saved for later", "Сохранено в «Смотреть позже»"));
            }
        }
        self.storage.save();
    }
    pub(super) fn open_library(&mut self, tab: DrawerTab) {
        self.set_popup(ActivePopup::None);
        self.drawer_open = false;
        self.toggle_drawer(Some(tab));
    }
    pub(super) fn save_later(&mut self) {
        if let Some(url) = self.current_url.clone() {
            if self.storage.later.contains(&url) {
                self.storage.later.retain(|v| v != &url);
                self.storage.save();
                self.show_toast(self.t("Removed from Watch later", "Убрано из «Смотреть позже»"));
            } else {
                self.submit(&url, Action::Later);
            }
        }
    }
    pub(super) fn bookmark(&mut self) {
        if let Some(url) = self.current_url.clone()
            && !self.player.state.is_loading
        {
            self.save_current_progress();
            let time = self.player.state.time_pos;
            self.storage.bookmarks.insert(
                0,
                Bookmark {
                    url,
                    time,
                    note: String::new(),
                },
            );
            self.storage.save();
            if self.mini.is_none() {
                self.open_library(DrawerTab::Bookmarks);
            } else {
                self.show_toast(self.t("Bookmark saved", "Закладка добавлена"));
            }
        }
    }
    pub(super) fn undo_skip(&mut self) {
        if let Some((pos, _)) = self.undo.take() {
            self.player.seek_absolute(pos);
            self.player.set_paused(false);
        }
    }
    pub(super) fn skip_notice(&mut self, ctx: &egui::Context) {
        let Some((_, at)) = self.undo else { return };
        if at.elapsed() >= Duration::from_secs(8) {
            self.undo = None;
            return;
        }
        Area::new(Id::new("undo-sponsor"))
            .order(Order::Foreground)
            .anchor(
                Align2::CENTER_BOTTOM,
                Vec2::new(0., if self.mini.is_some() { -74. } else { -148. }),
            )
            .show(ctx, |ui| {
                glass_popup_frame(1.).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(self.t("Sponsor skipped", "Интеграция пропущена"));
                        if ui.button(self.t("Undo (Z)", "Отмена (Z)")).clicked() {
                            self.undo_skip();
                        }
                    })
                });
            });
    }
    pub(super) fn render_drawer(&mut self, ctx: &egui::Context) {
        if !self.drawer_open {
            self.drawer_rect = None;
            return;
        }
        self.drawer_rect = Some(panels::panel(
            ctx,
            self.show_home,
            "library",
            492.,
            |ui, h| self.library_content(ui, h),
        ));
    }
    fn library_content(&mut self, ui: &mut Ui, height: f32) {
        let ctx = &ui.ctx().clone();
        let w = ui.available_width();
        if panels::heading(ui, self.t("Library", "Библиотека")) {
            self.drawer_open = false;
        }
        ui.add_space(9.);
        let (bar, _) = ui.allocate_exact_size(vec2(w, 40.), Sense::hover());
        let p = ui.painter().clone();
        p.hline(bar.x_range(), bar.bottom(), Stroke::new(1_f32, EDGE));
        let tabs = [
            (DrawerTab::Queue, self.t("Queue", "Очередь")),
            (DrawerTab::History, self.t("History", "История")),
            (DrawerTab::Later, self.t("Watch later", "Смотреть позже")),
            (DrawerTab::Bookmarks, self.t("Bookmarks", "Закладки")),
        ];
        let widths = tabs.map(|(_, text)| {
            p.layout_no_wrap(text.into(), font(14., "semibold"), FG)
                .size()
                .x
        });
        let space = (bar.width() - widths.iter().sum::<f32>()) / 4.;
        let mut x = bar.left();
        for ((tab, text), width) in tabs.into_iter().zip(widths) {
            let r = Rect::from_min_size(egui::pos2(x, bar.top()), vec2(width + space, 40.));
            x = r.right();
            let response = ui
                .interact(r, ui.id().with(("tab", tab as u8)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            if response.clicked() && tab != self.drawer_tab {
                self.drawer_tab = tab;
                self.search.clear();
            }
            let selected = self.drawer_tab == tab;
            if selected {
                p.rect_filled(
                    Rect::from_center_size(r.center_bottom(), vec2(width + 14., 2.5)),
                    2,
                    HI,
                );
            }
            p.text(
                r.center() - vec2(0., 2.),
                Align2::CENTER_CENTER,
                text,
                font(14., "semibold"),
                if selected {
                    HI
                } else if response.hovered() {
                    FG
                } else {
                    SUB
                },
            );
        }
        ui.add_space(17.);
        let tab = self.drawer_tab;
        if matches!(tab, DrawerTab::Queue | DrawerTab::Later) {
            ui.horizontal(|ui| {
                let hint = self.t("Link or file path", "Ссылка или путь к файлу");
                let edit = text_field(ui, &mut self.queue_input, hint, false, w - 126.);
                let (r, button) = ui.allocate_exact_size(vec2(118., 38.), Sense::click());
                let button = button.on_hover_cursor(CursorIcon::PointingHand);
                let paste = self.queue_input.trim().is_empty();
                p.rect_filled(
                    r,
                    10,
                    if button.hovered() {
                        Color32::from_rgb(35, 72, 97)
                    } else {
                        Color32::from_rgb(29, 55, 75)
                    },
                );
                let (icon, text) = if paste {
                    (SvgIcon::Clipboard, self.t("Paste", "Вставить"))
                } else {
                    (SvgIcon::Plus, self.t("Add", "Добавить"))
                };
                icon.image(17., HI).paint_at(
                    ui,
                    Rect::from_center_size(r.left_center() + vec2(20., 0.), Vec2::splat(17.)),
                );
                p.text(
                    r.center() + vec2(11., 0.),
                    Align2::CENTER_CENTER,
                    text,
                    font(14., "semibold"),
                    HI,
                );
                if button.clicked() || edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
                {
                    let raw = if paste {
                        arboard::Clipboard::new()
                            .and_then(|mut cb| cb.get_text())
                            .unwrap_or_default()
                    } else {
                        self.queue_input.clone()
                    };
                    if raw.lines().any(|v| sanitize_input_url(v).is_some()) {
                        self.queue_input.clear();
                    }
                    self.submit(
                        &raw,
                        if tab == DrawerTab::Queue {
                            Action::Queue
                        } else {
                            Action::Later
                        },
                    );
                }
            });
        } else {
            let hint = if tab == DrawerTab::Bookmarks {
                self.t(
                    "Search by title, link or note",
                    "Поиск по названию, ссылке или заметке",
                )
            } else {
                self.t("Search history", "Поиск по истории")
            };
            text_field(ui, &mut self.search, hint, true, w);
        }
        ui.add_space(9.);
        let list_h = (height - 143.).max(60.);
        let needle = self.search.trim().to_lowercase();
        let count = match tab {
            DrawerTab::Queue => self.storage.queue.len(),
            DrawerTab::History => self.storage.history.len(),
            DrawerTab::Later => self.storage.later.len(),
            DrawerTab::Bookmarks => self.storage.bookmarks.len(),
        };
        let mut remove = None;
        let mut play = None;
        let mut move_by = None;
        let mut found = false;
        ScrollArea::vertical()
            .id_salt(("library-scroll", tab as u8))
            .max_height(list_h)
            .show(ui, |ui| {
                for i in 0..count {
                    let url = match tab {
                        DrawerTab::Queue => &self.storage.queue[i],
                        DrawerTab::Later => &self.storage.later[i],
                        DrawerTab::History => &self.storage.history[i].url,
                        DrawerTab::Bookmarks => &self.storage.bookmarks[i].url,
                    }
                    .clone();
                    let info = if tab == DrawerTab::History {
                        self.storage.history_info(i)
                    } else {
                        self.storage.info(&url)
                    };
                    let mark =
                        (tab == DrawerTab::Bookmarks).then(|| self.storage.bookmarks[i].clone());
                    if !needle.is_empty()
                        && !info.title.to_lowercase().contains(&needle)
                        && !url.to_lowercase().contains(&needle)
                        && !mark
                            .as_ref()
                            .is_some_and(|m| m.note.to_lowercase().contains(&needle))
                    {
                        continue;
                    }
                    found = true;
                    ui.push_id((tab as u8, i), |ui| {
                        let stamp = mark.as_ref().map(|m| m.time).or_else(|| {
                            if tab == DrawerTab::History {
                                self.storage.resume_for(&self.storage.history[i])
                            } else {
                                None
                            }
                        });
                        ui.add_space(10.);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.;
                            let buttons = if tab == DrawerTab::Queue { 3. } else { 2. };
                            let (r, resp) = ui.allocate_exact_size(
                                vec2(ui.available_width() - buttons * 32., 48.),
                                Sense::click(),
                            );
                            if ui.is_rect_visible(r) {
                                let tex = self.covers.get(
                                    ctx,
                                    &url,
                                    self.storage.media.contains_key(&url),
                                );
                                let thumb = Rect::from_min_size(r.min, vec2(84., 48.));
                                home::cover(ui, thumb, tex.as_ref(), false);
                                let svc = self.service(&url);
                                let subtitle = if let Some(pos) = stamp {
                                    format!("{}  ·  {svc}", format_time(pos))
                                } else if info.duration > 0. {
                                    format!("{svc}  ·  {}", format_time(info.duration))
                                } else {
                                    svc.into()
                                };
                                let name = clean_display_text(&info.title);
                                let title_color = if resp.hovered() { HI } else { FG };
                                home::title(
                                    ui.painter(),
                                    r.min + vec2(96., 13.),
                                    &name,
                                    r.width() - 100.,
                                    14.5,
                                    "semibold",
                                    title_color,
                                );
                                home::title(
                                    ui.painter(),
                                    r.min + vec2(96., 35.),
                                    &subtitle,
                                    r.width() - 100.,
                                    13.,
                                    "body",
                                    SUB,
                                );
                                if resp.clicked() {
                                    play = Some((i, url.clone(), mark.as_ref().map(|m| m.time)));
                                }
                                resp.on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text(format!("{name}\n{url}"));
                            }
                            if tab == DrawerTab::Queue {
                                for (delta, enabled) in [(-1, i > 0), (1, i + 1 < count)] {
                                    let (r, btn) = ui.allocate_exact_size(
                                        Vec2::splat(30.),
                                        if enabled {
                                            Sense::click()
                                        } else {
                                            Sense::hover()
                                        },
                                    );
                                    let dir = delta as f32;
                                    let color = if !enabled {
                                        Color32::from_rgb(63, 74, 89)
                                    } else if btn.hovered() {
                                        HI
                                    } else {
                                        SUB
                                    };
                                    ui.painter().add(egui::Shape::line(
                                        vec![
                                            r.center() + vec2(-4., -2. * dir),
                                            r.center() + vec2(0., 2. * dir),
                                            r.center() + vec2(4., -2. * dir),
                                        ],
                                        Stroke::new(1.6_f32, color),
                                    ));
                                    if enabled
                                        && btn.on_hover_cursor(CursorIcon::PointingHand).clicked()
                                    {
                                        move_by = Some((i, delta));
                                    }
                                }
                            } else if let Some(m) = &mark {
                                if svg_icon_button(
                                    ui,
                                    SvgIcon::Clipboard,
                                    30.,
                                    15.,
                                    false,
                                    1.,
                                    self.t("Copy timestamp link", "Скопировать с таймкодом"),
                                )
                                .clicked()
                                {
                                    ctx.copy_text(timed_link(&url, m.time));
                                    self.show_toast(self.t("Copied", "Скопировано"));
                                }
                            } else if svg_icon_button(
                                ui,
                                SvgIcon::Plus,
                                30.,
                                15.,
                                false,
                                1.,
                                self.t("Add to queue", "В очередь"),
                            )
                            .clicked()
                            {
                                self.submit(&url, Action::Queue);
                            }
                            if svg_icon_button(
                                ui,
                                SvgIcon::Close,
                                30.,
                                14.,
                                false,
                                1.,
                                self.t("Remove", "Убрать"),
                            )
                            .clicked()
                            {
                                remove = Some((i, url));
                            }
                        });
                        if mark.is_some() {
                            ui.add_space(8.);
                            let hint = self.t("Add a note…", "Добавить заметку…");
                            if text_field(
                                ui,
                                &mut self.storage.bookmarks[i].note,
                                hint,
                                false,
                                ui.available_width(),
                            )
                            .changed()
                            {
                                self.storage.save();
                            }
                        }
                        ui.add_space(10.);
                        if i + 1 < count {
                            panels::rule(ui);
                        }
                    });
                }
                if !found {
                    let (headline, hint, icon) = if !needle.is_empty() {
                        (
                            self.t("No results", "Ничего не найдено"),
                            self.t("Try a different search.", "Попробуйте другой запрос."),
                            SvgIcon::Queue,
                        )
                    } else {
                        match tab {
                            DrawerTab::Queue => (
                                self.t("Your queue is empty", "Очередь пуста"),
                                self.t(
                                    "Paste a link to add your first video.",
                                    "Вставьте ссылку, чтобы добавить первое видео.",
                                ),
                                SvgIcon::Queue,
                            ),
                            DrawerTab::History => (
                                self.t("No history yet", "История пуста"),
                                self.t(
                                    "Videos you play will appear here.",
                                    "Здесь появятся просмотренные видео.",
                                ),
                                SvgIcon::Clock,
                            ),
                            DrawerTab::Later => (
                                self.t("No saved videos", "Нет отложенных видео"),
                                self.t(
                                    "Press W during playback to save a video.",
                                    "Нажмите W при просмотре, чтобы отложить видео.",
                                ),
                                SvgIcon::Clock,
                            ),
                            DrawerTab::Bookmarks => (
                                self.t("No bookmarks yet", "Закладок пока нет"),
                                self.t(
                                    "Press B during playback to mark a moment.",
                                    "Нажмите B во время просмотра, чтобы сохранить момент.",
                                ),
                                SvgIcon::Bookmark,
                            ),
                        }
                    };
                    let (empty, _) = ui.allocate_exact_size(
                        vec2(ui.available_width(), list_h.clamp(92., 162.)),
                        Sense::hover(),
                    );
                    let center = empty.center();
                    let at = center - vec2(0., 27.);
                    ui.painter()
                        .circle_filled(at, 20., Color32::from_rgb(26, 44, 60));
                    icon.image(20., HI)
                        .paint_at(ui, Rect::from_center_size(at, Vec2::splat(20.)));
                    ui.painter().text(
                        center + vec2(0., 14.),
                        Align2::CENTER_CENTER,
                        headline,
                        font(16., "semibold"),
                        FG,
                    );
                    ui.painter().text(
                        center + vec2(0., 39.),
                        Align2::CENTER_CENTER,
                        hint,
                        font(13.5, "body"),
                        SUB,
                    );
                }
            });
        if let Some((i, d)) = move_by
            && let Some(n) = i.checked_add_signed(d)
            && n < count
        {
            self.storage.queue.swap(i, n);
            self.storage.save();
        }
        if let Some((i, url)) = remove {
            match tab {
                DrawerTab::Queue => {
                    self.storage.queue.remove(i);
                }
                DrawerTab::History => self.storage.remove_history(&url),
                DrawerTab::Bookmarks => {
                    self.storage.bookmarks.remove(i);
                }
                DrawerTab::Later => {
                    self.storage.later.remove(i);
                }
            }
            self.storage.prune();
            self.storage.save();
        }
        if let Some((i, url, pos)) = play {
            if tab == DrawerTab::Queue {
                self.storage.queue.remove(i);
                self.storage.save();
            }
            if self.current_url.as_ref() == Some(&url) && !self.player.state.is_idle {
                self.drawer_open = false;
                self.show_home = false;
                if let Some(p) = pos {
                    self.player.seek_absolute(p);
                }
                self.player.set_paused(false);
            } else {
                self.play_url(url, pos);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn picker_filters_video_extensions() {
        for f in [
            "Кино.МКВ",
            "file.txt",
            "audio.m4a",
            "image.png",
            "clip.mp4.txt",
            "clip.mp3",
            "sub.srt",
            "untitled",
        ] {
            assert!(!video_extension(f.as_ref()));
        }
        for f in [
            "Фильм.MKV",
            "test.Mp4",
            "123.mov",
            "movie.avi",
            "film.webm",
            "film.m2ts",
        ] {
            assert!(video_extension(f.as_ref()));
        }
    }
}
