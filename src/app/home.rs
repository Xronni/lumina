use super::*;
use egui::{FontFamily, FontId, Painter, Shape, TextureHandle, pos2, vec2};
pub(super) const FG: Color32 = Color32::from_rgb(242, 246, 253);
pub(super) const SUB: Color32 = Color32::from_rgb(163, 175, 191);
pub(super) const HI: Color32 = Color32::from_rgb(105, 211, 255);
pub(super) const CARD: Color32 = Color32::from_rgb(19, 24, 33);
pub(super) const EDGE: Color32 = Color32::from_rgb(43, 49, 60);
pub(super) const DARK: Color32 = Color32::from_rgb(9, 33, 49);
pub(super) fn font(size: f32, weight: &str) -> FontId {
    FontId::new(
        (size * 0.955 * 2.).round() * 0.5,
        FontFamily::Name(weight.into()),
    )
}
fn rect(o: Pos2, x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(o + vec2(x, y), vec2(w, h))
}
fn label(p: &Painter, at: Pos2, s: &str, size: f32, weight: &str, c: Color32) {
    p.text(at, Align2::LEFT_CENTER, s, font(size, weight), c);
}
pub(super) fn title(p: &Painter, at: Pos2, s: &str, w: f32, size: f32, weight: &str, c: Color32) {
    let mut job = egui::text::LayoutJob::simple_singleline(
        s.replace(['\n', '\r'], " "),
        font(size, weight),
        c,
    );
    job.wrap.max_width = w;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = p.layout_job(job);
    p.galley(at - vec2(0., galley.size().y * 0.5), galley, c);
}
fn hit(ui: &Ui, r: Rect, key: impl std::hash::Hash) -> egui::Response {
    ui.interact(r, ui.id().with(key), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
}
fn play(p: &Painter, at: Pos2, s: f32, c: Color32) {
    p.add(Shape::convex_polygon(
        vec![
            at + vec2(-0.68 * s, -s),
            at + vec2(s, 0.),
            at + vec2(-0.68 * s, s),
        ],
        c,
        Stroke::NONE,
    ));
}
fn path(p: &Painter, at: Pos2, points: &[(f32, f32)], color: Color32) {
    p.add(Shape::line(
        points.iter().map(|&(x, y)| at + vec2(x, y)).collect(),
        Stroke::new(1.55_f32, color),
    ));
}
pub(super) fn cover(ui: &Ui, r: Rect, tex: Option<&TextureHandle>, hero: bool) {
    let p = ui.painter();
    let radius = if hero {
        18
    } else if r.width() < 100. {
        6
    } else {
        11
    };
    if let Some(tex) = tex {
        let ratio = r.aspect_ratio() / tex.aspect_ratio();
        let crop = vec2(ratio.min(1.), (1. / ratio).min(1.));
        let uv = Rect::from_center_size(pos2(0.5, 0.5 + 0.01 * (1. - crop.y)), crop);
        p.add(
            egui::epaint::RectShape::filled(r, radius, Color32::WHITE).with_texture(tex.id(), uv),
        );
    } else {
        p.rect_filled(r, radius, Color32::from_rgb(23, 36, 51));
        play(
            p,
            r.center(),
            (r.height() / 8.).min(15.),
            Color32::from_rgb(87, 122, 148),
        );
    }
    if hero {
        // A sampled gradient, painted inside the same rounded geometry as the cover.
        let shade = ui
            .ctx()
            .data_mut(|d| d.get_temp::<TextureHandle>(Id::new("hero-shade")))
            .unwrap_or_else(|| {
                let mut img = egui::ColorImage::new([128, 32], Color32::TRANSPARENT);
                for y in 0..32 {
                    for x in 0..128 {
                        let f = (0.01 + 0.99 / (1. + (-(x as f32 / 127. - 0.585) * 12.).exp()))
                            * (1. - 0.32 * (y as f32 / 31.).powi(3));
                        img[(x, y)] =
                            Color32::from_rgba_unmultiplied(16, 24, 36, ((1. - f) * 255.) as u8);
                    }
                }
                let tex = ui.ctx().load_texture("shade", img, Default::default());
                ui.ctx()
                    .data_mut(|d| d.insert_temp(Id::new("hero-shade"), tex.clone()));
                tex
            });
        p.add(
            egui::epaint::RectShape::filled(r, radius, Color32::WHITE)
                .with_texture(shade.id(), Rect::from_min_max(Pos2::ZERO, pos2(1., 1.))),
        );
    }
}
fn wallpaper(ctx: &egui::Context) -> TextureHandle {
    let key = Id::new("alps");
    if let Some(tex) = ctx.data_mut(|d| d.get_temp::<TextureHandle>(key)) {
        return tex;
    }
    let img = image::load_from_memory(include_bytes!("../../assets/alps.jpg"))
        .unwrap()
        .to_rgb8();
    let tex = ctx.load_texture(
        "alps",
        egui::ColorImage::from_rgb([img.width() as usize, img.height() as usize], img.as_raw()),
        Default::default(),
    );
    ctx.data_mut(|d| d.insert_temp(key, tex.clone()));
    tex
}
impl LuminaApp {
    pub(super) fn service(&self, url: &str) -> &'static str {
        match detect_service(url).0 {
            "Файл" => self.t("File", "Файл"),
            "VK Video" => self.t("VK Video", "VK Видео"),
            s => s,
        }
    }
    pub(super) fn render_home_screen(&mut self, ctx: &egui::Context) {
        CentralPanel::default()
            .frame(Frame::NONE.fill(BG_VOID))
            .show(ctx, |ui| {
                let width = ui.available_width();
                let w = (width - 40.).clamp(280., 1072.);
                let left = ui.cursor().min + vec2(((width - w) * 0.5).max(0.), 0.);
                self.header(ui, left, w);
                ui.allocate_space(vec2(1., 62.));
                let modal = self.drawer_open || self.active_popup == ActivePopup::Settings;
                ScrollArea::vertical()
                    .enable_scrolling(!modal)
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.home_content(ui));
                if self.drawer_open || self.active_popup == ActivePopup::Settings {
                    let mut area = ctx.screen_rect();
                    area.min.y += 70.;
                    ui.painter()
                        .rect_filled(area, 0, Color32::from_black_alpha(54));
                    // A click on the dimmed content dismisses the panel, not the video underneath.
                    ui.interact(area, Id::new("panel-backdrop"), Sense::click_and_drag());
                }
            });
    }
    fn home_content(&mut self, ui: &mut Ui) {
        let width = ui.available_width();
        let w = (width - 40.).clamp(280., 1072.);
        let o = ui.cursor().min + vec2(((width - w) * 0.5).max(0.), -70.);
        self.composer(ui, o, w);
        let mut y = 172.;
        if let Some(url) = self.failed_url.clone() {
            y += self.error_banner(ui, o + vec2(0., y - 8.), w, &url) + 18.;
        }
        self.hero(ui, o + vec2(0., y), w);
        y += 260.;
        let queue: Vec<_> = self.storage.queue.iter().take(4).cloned().collect();
        y += self.shelf(ui, o + vec2(0., y), w, queue, DrawerTab::Queue);
        if !self.storage.later.is_empty() {
            let items = self.storage.later.iter().take(4).cloned().collect();
            y += self.shelf(ui, o + vec2(0., y), w, items, DrawerTab::Later);
        }
        ui.allocate_space(vec2(1., y + 26. - 70.));
    }
    fn error_banner(&mut self, ui: &Ui, o: Pos2, w: f32, url: &str) -> f32 {
        let web = url.starts_with("https://") || url.starts_with("http://");
        let reason = self.player.state.last_error.as_deref().unwrap_or_default();
        let heading = if web {
            self.t("Couldn’t load video", "Не удалось загрузить видео")
        } else {
            self.t("Couldn’t open file", "Не удалось открыть файл")
        };
        let detail = if !web {
            self.t(
                "Check the file location and video format.",
                "Проверьте расположение и формат файла.",
            )
        } else if self.player.ytdl_path().is_none() {
            self.t(
                "This site may require yt-dlp. Check your installation.",
                "Для этого сайта может понадобиться yt-dlp. Проверьте установку.",
            )
        } else if reason == "unrecognized file format" {
            self.t(
                "No playable stream was found at this link.",
                "По этой ссылке не найден доступный видеопоток.",
            )
        } else {
            self.t(
                "Check the link and whether the video opens in your browser.",
                "Проверьте ссылку и доступность видео в браузере.",
            )
        };
        let p = ui.painter();
        let compact = w < 830.;
        let h = if compact { 112. } else { 76. };
        let banner = rect(o, 0., 0., w, h);
        p.rect(
            banner,
            13,
            Color32::from_rgb(35, 24, 31),
            Stroke::new(1_f32, Color32::from_rgb(77, 44, 54)),
            StrokeKind::Inside,
        );
        let mid = if compact { 34. } else { h / 2. };
        let icon = o + vec2(30., mid);
        p.circle_stroke(icon, 9., Stroke::new(1.7_f32, DANGER));
        path(p, icon, &[(0., -4.5), (0., 1.5)], DANGER);
        p.circle_filled(icon + vec2(0., 4.5), 1., DANGER);
        let close = hit(ui, rect(o, w - 46., mid - 16., 32., 32.), "dismiss-error")
            .on_hover_text(self.t("Dismiss", "Закрыть"));
        if close.hovered() {
            p.rect_filled(close.rect, 9, Color32::from_rgb(62, 40, 47));
        }
        SvgIcon::Close
            .image(19., if close.hovered() { FG } else { SUB })
            .paint_at(ui, close.rect.shrink(6.5));
        let action_width = if web { 285. } else { 110. };
        let action_x = if compact { 50. } else { w - 58. - action_width };
        let action_y = if compact { 84. } else { mid };
        let text_width = if compact { w - 110. } else { action_x - 68. };
        title(
            p,
            o + vec2(52., mid - 11.),
            heading,
            text_width,
            15.5,
            "semibold",
            FG,
        );
        title(
            p,
            o + vec2(52., mid + 12.),
            detail,
            text_width,
            13.5,
            "body",
            Color32::from_rgb(202, 180, 189),
        );
        if !reason.is_empty() {
            ui.interact(
                rect(o, 50., mid - 22., text_width, 44.),
                Id::new("load-detail"),
                Sense::hover(),
            )
            .on_hover_text(reason);
        }
        let retry = hit(
            ui,
            rect(o, action_x, action_y - 17., 110., 34.),
            "retry-error",
        );
        p.rect_filled(
            retry.rect,
            9,
            if retry.hovered() {
                Color32::from_rgb(94, 57, 65)
            } else {
                Color32::from_rgb(70, 42, 51)
            },
        );
        p.text(
            retry.rect.center(),
            Align2::CENTER_CENTER,
            self.t("Retry", "Повторить"),
            font(14., "semibold"),
            FG,
        );
        if web {
            let browser = hit(
                ui,
                rect(o, action_x + 120., action_y - 17., 165., 34.),
                "open-failed-link",
            );
            p.text(
                browser.rect.center(),
                Align2::CENTER_CENTER,
                self.t("Open in browser", "Открыть в браузере"),
                font(14., "semibold"),
                if browser.hovered() { FG } else { HI },
            );
            if browser.clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(url));
            }
        }
        if retry.clicked() {
            self.play_url(url.to_owned(), self.failed_position);
        }
        if close.clicked() {
            self.failed_url = None;
            self.failed_position = None;
        }
        h
    }
    fn header(&mut self, ui: &mut Ui, o: Pos2, w: f32) {
        let p = ui.painter().clone();
        p.image(
            self.logo.id(),
            rect(o, 0., 25., 32., 35.),
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
        label(&p, o + vec2(42., 42.), "Lumina", 25., "bold", FG);
        let narrow = w < 752.;
        let mut edge = w;
        let mut nav = |text: &str, length: f32, selected: bool| {
            let width = if narrow { 42. } else { length };
            edge -= width;
            let resp = hit(ui, rect(o, edge, 23., width, 38.), text);
            let color = if selected {
                HI
            } else if resp.hovered() {
                FG
            } else {
                SUB
            };
            if selected || resp.hovered() {
                p.rect_filled(
                    resp.rect,
                    10,
                    if selected {
                        Color32::from_rgb(22, 43, 59)
                    } else {
                        CARD
                    },
                );
            }
            let icon = resp.rect.left_center() + vec2(21., 0.);
            if !narrow {
                label(&p, icon + vec2(18., 0.), text, 15., "medium", color);
            }
            edge -= if narrow { 6. } else { 10. };
            let resp = if narrow {
                resp.on_hover_text(text)
            } else {
                resp
            };
            (icon, color, resp.clicked())
        };
        let (at, color, clicked) = nav(
            self.t("Settings", "Настройки"),
            128.,
            self.active_popup == ActivePopup::Settings,
        );
        SvgIcon::Settings
            .image(18., color)
            .paint_at(ui, Rect::from_center_size(at, Vec2::splat(18.)));
        if clicked {
            self.toggle_popup(ActivePopup::Settings);
        }
        for (tab, text, width) in [
            (DrawerTab::History, self.t("History", "История"), 111.),
            (DrawerTab::Bookmarks, self.t("Bookmarks", "Закладки"), 134.),
            (
                DrawerTab::Later,
                self.t("Watch later", "Смотреть позже"),
                171.,
            ),
        ] {
            let active = self.drawer_open && self.drawer_tab == tab;
            let (at, color, clicked) = nav(text, width, active);
            match tab {
                DrawerTab::History => {
                    p.circle_stroke(at, 8., Stroke::new(1.45_f32, color));
                    path(&p, at, &[(-10., -6.), (-10., -1.), (-5., -1.)], color);
                    path(&p, at, &[(0., -5.), (0., 0.), (4., 2.)], color);
                }
                DrawerTab::Bookmarks => path(
                    &p,
                    at,
                    &[
                        (-6., 8.),
                        (-6., -8.),
                        (6., -8.),
                        (6., 8.),
                        (0., 4.),
                        (-6., 8.),
                    ],
                    color,
                ),
                _ => {
                    p.circle_stroke(at, 8., Stroke::new(1.5_f32, color));
                    play(&p, at, 3.5, color);
                }
            }
            if clicked {
                if active {
                    self.drawer_open = false;
                } else {
                    self.open_library(tab);
                }
            }
        }
    }
    fn composer(&mut self, ui: &mut Ui, o: Pos2, w: f32) {
        let p = ui.painter().clone();
        let compact = w < 870.;
        let fw = if compact { 58. } else { 166. };
        let field = rect(o, 0., 88., w - fw - 12., 58.);
        let folder = rect(o, w - fw, 88., fw, 58.);
        let input = Id::new("composer_input");
        let focused = ui.memory(|m| m.has_focus(input));
        p.rect(
            field,
            14,
            CARD,
            Stroke::new(1_f32, if focused { HI } else { EDGE }),
            StrokeKind::Inside,
        );
        let link = o + vec2(34., 117.);
        for sign in [1., -1.] {
            let points: Vec<_> = (0..=14)
                .map(|i| {
                    let a = (i as f32 / 14. - 0.5) * std::f32::consts::PI;
                    link + vec2(sign * (6. + 5. * a.cos()), 5. * a.sin())
                })
                .collect();
            p.add(Shape::line(points, Stroke::new(1.5_f32, SUB)));
            for y in [-5., 5.] {
                path(&p, link, &[(sign * 6., y), (sign, y)], SUB);
            }
        }
        path(&p, link, &[(-5., 0.), (6., 0.)], SUB);
        let bw = if compact { 116. } else { 264. };
        let b = rect(o, field.width() - bw - 8., 96., bw, 42.);
        let r = hit(ui, b, "paste");
        p.rect_filled(
            b,
            10,
            if r.hovered() {
                Color32::from_rgb(37, 76, 103)
            } else {
                Color32::from_rgb(34, 59, 80)
            },
        );
        play(&p, b.min + vec2(22., 21.), 6., HI);
        let filled = !self.url_input.trim().is_empty();
        label(
            &p,
            b.min + vec2(40., 21.),
            if filled {
                self.t("Play", "Смотреть")
            } else if compact {
                self.t("Paste", "Вставить")
            } else {
                self.t("Paste and play", "Вставить и смотреть")
            },
            14.,
            "semibold",
            HI,
        );
        if !compact {
            let badge = rect(b.min, 202., 10., 51., 22.);
            p.rect_filled(badge, 5, Color32::from_rgb(22, 42, 61));
            p.text(
                badge.center(),
                Align2::CENTER_CENTER,
                if filled { "Enter" } else { "Ctrl+V" },
                font(12., "semibold"),
                HI,
            );
        }
        let edit_rect = rect(o, 62., 101., field.width() - bw - 86., 32.);
        let hint = self.t(
            "Paste a link or drop a file",
            "Вставьте ссылку или перетащите файл",
        );
        let edit = ui
            .new_child(egui::UiBuilder::new().max_rect(edit_rect))
            .put(
                edit_rect,
                TextEdit::singleline(&mut self.url_input)
                    .id(input)
                    .font(font(16., "body"))
                    .text_color(FG)
                    .margin(0.)
                    .frame(false)
                    .vertical_align(Align::Center)
                    .desired_width(edit_rect.width()),
            );
        if self.url_input.is_empty() && !focused {
            title(
                &p,
                edit_rect.left_center(),
                hint,
                edit_rect.width(),
                16.,
                "body",
                SUB,
            );
        }
        if r.clicked() || edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            if self.url_input.trim().is_empty() {
                self.paste_and_play();
            } else {
                let raw = std::mem::take(&mut self.url_input);
                self.submit(&raw, Action::Play);
            }
        }
        let open = hit(ui, folder, "files")
            .on_hover_text(self.t("Open file (Ctrl+O)", "Открыть файл (Ctrl+O)"));
        p.rect(
            folder,
            14,
            if open.hovered() {
                Color32::from_rgb(31, 39, 51)
            } else {
                CARD
            },
            Stroke::new(1_f32, EDGE),
            StrokeKind::Inside,
        );
        path(
            &p,
            folder.min + vec2(20., 22.),
            &[
                (0., 14.),
                (0., 0.),
                (7., 0.),
                (10., 3.),
                (18., 3.),
                (18., 14.),
                (0., 14.),
            ],
            FG,
        );
        if !compact {
            label(
                &p,
                folder.min + vec2(50., 29.),
                self.t("Open file", "Открыть файл"),
                14.5,
                "semibold",
                FG,
            );
        }
        if open.clicked() {
            self.pick_files(ui.ctx());
        }
    }
    fn hero(&mut self, ui: &Ui, o: Pos2, w: f32) {
        let p = ui.painter();
        let r = rect(o, 0., 0., w, 260.);
        let active = self
            .current_url
            .clone()
            .filter(|_| !self.player.state.is_idle);
        let next = active.clone().or_else(|| {
            self.storage
                .history
                .iter()
                .find(|h| self.storage.resume_for(h).is_some())
                .map(|h| h.url.clone())
        });
        let Some(url) = next else {
            cover(ui, r, Some(&wallpaper(ui.ctx())), true);
            label(p, o + vec2(34., 44.), "LUMINA", 12.5, "bold", HI);
            label(
                p,
                o + vec2(33., 89.),
                self.t("Your videos in one place", "Все видео в одном месте"),
                if w < 800. { 27. } else { 34. },
                "bold",
                FG,
            );
            label(
                p,
                o + vec2(34., 131.),
                self.t(
                    "Paste a link or drop your videos here.",
                    "Вставьте ссылку или перетащите сюда видео.",
                ),
                15.,
                "body",
                SUB,
            );
            let b = rect(o, 34., 182., 192., 44.);
            let resp = hit(ui, b, "first-paste");
            p.rect_filled(b, 11, if resp.hovered() { FG } else { HI });
            play(p, b.min + vec2(24., 22.), 7., DARK);
            label(
                p,
                b.min + vec2(44., 22.),
                self.t("Paste a link", "Вставить ссылку"),
                15.,
                "bold",
                DARK,
            );
            if resp.clicked() {
                self.paste_and_play();
            }
            return;
        };
        let mut info = self.storage.info(&url);
        if active.is_some() && !self.player.state.media_title.is_empty() {
            info.title = self.player.state.media_title.clone();
        }
        let tex = self
            .covers
            .get(ui.ctx(), &url, self.storage.media.contains_key(&url));
        let art = tex.unwrap_or_else(|| wallpaper(ui.ctx()));
        cover(ui, r, Some(&art), true);
        let pos = if active.is_some() {
            self.player.state.time_pos
        } else {
            self.storage.find_resume_pos(&url).unwrap_or_default()
        };
        let dur = if active.is_some() {
            self.player.state.duration
        } else {
            info.duration
        };
        let name = clean_display_text(&info.title).replace(['\n', '\r'], " ");
        let max_width = w * 0.56;
        let big = font(if w < 800. { 28. } else { 34. }, "bold");
        let long = p.layout_no_wrap(name.clone(), big.clone(), FG).size().x > max_width;
        label(
            p,
            o + vec2(34., if long { 30. } else { 38. }),
            self.t("CONTINUE WATCHING", "ПРОДОЛЖИТЬ ПРОСМОТР"),
            12.5,
            "bold",
            HI,
        );
        if long {
            let mut job = egui::text::LayoutJob::simple(
                name.clone(),
                font(if w < 800. { 22. } else { 26. }, "bold"),
                FG,
                max_width,
            );
            job.wrap.max_rows = 2;
            let text = p.layout_job(job);
            p.galley(o + vec2(33., 77. - text.size().y * 0.5), text, FG);
            ui.interact(
                rect(o, 33., 43., max_width, 68.),
                Id::new("resume-title"),
                Sense::hover(),
            )
            .on_hover_text(name);
        } else {
            p.text(o + vec2(33., 79.), Align2::LEFT_CENTER, name, big, FG);
        }
        let mut desc = self.service(&url).to_owned();
        if !info.author.is_empty() {
            desc.push_str("   ·   ");
            desc.push_str(&info.author);
        }
        title(
            p,
            o + vec2(34., if long { 125. } else { 113. }),
            &desc,
            w * 0.56,
            15.,
            "body",
            SUB,
        );
        if dur > 0. {
            let o = if long { o + vec2(0., 7.) } else { o };
            p.rect_filled(
                rect(o, 34., 149., 240., 4.),
                2,
                Color32::from_rgb(68, 81, 96),
            );
            p.rect_filled(
                rect(o, 34., 149., 240. * (pos / dur).clamp(0., 1.) as f32, 4.),
                2,
                HI,
            );
            label(
                p,
                o + vec2(287., 151.),
                &format!("{}  /  {}", format_time(pos), format_time(dur)),
                13.5,
                "medium",
                Color32::from_rgb(215, 227, 237),
            );
        }
        let b = rect(o, 34., 182., if pos >= 3600. { 220. } else { 191. }, 44.);
        let resp = hit(ui, b, "resume");
        p.rect_filled(b, 11, if resp.hovered() { FG } else { HI });
        play(p, b.min + vec2(24., 22.), 7., DARK);
        label(
            p,
            b.min + vec2(44., 22.),
            &format!("{} {}", self.t("Resume at", "Смотреть с"), format_time(pos)),
            15.,
            "bold",
            DARK,
        );
        let reset = hit(
            ui,
            Rect::from_min_size(b.right_top() + vec2(12., 0.), vec2(112., 44.)),
            "restart",
        );
        label(
            p,
            b.right_center() + vec2(22., 0.),
            self.t("Start over", "С начала"),
            14.5,
            "semibold",
            if reset.hovered() { HI } else { FG },
        );
        if resp.clicked() || reset.clicked() {
            if active.is_some() {
                self.show_home = false;
                if reset.clicked() {
                    self.player.seek_absolute(0.);
                }
                self.player.set_paused(false);
            } else {
                self.play_url(url, Some(if reset.clicked() { 0. } else { pos }));
            }
        }
    }
    fn shelf(&mut self, ui: &mut Ui, o: Pos2, w: f32, items: Vec<String>, tab: DrawerTab) -> f32 {
        let q = tab == DrawerTab::Queue;
        let p = ui.painter().clone();
        let total = if q {
            self.storage.queue.len()
        } else {
            self.storage.later.len()
        };
        if items.is_empty() {
            let row = rect(o, 0., 26., w, 100.);
            let add = hit(ui, row, "add-queue");
            p.rect(
                row,
                15,
                SURFACE_CARD,
                Stroke::new(
                    1_f32,
                    if add.hovered() {
                        Color32::from_rgb(56, 83, 103)
                    } else {
                        Color32::from_rgb(31, 37, 47)
                    },
                ),
                StrokeKind::Inside,
            );
            let center = row.left_center() + vec2(46., 0.);
            p.rect_filled(
                Rect::from_center_size(center, Vec2::splat(46.)),
                13,
                Color32::from_rgb(25, 36, 49),
            );
            for i in [-1, 0, 1] {
                let y = i as f32 * 6.;
                path(
                    &p,
                    center,
                    &[(-10., y), (if i < 0 { 10. } else { 1. }, y)],
                    HI,
                );
            }
            play(&p, center + vec2(7., 4.), 4.5, HI);
            label(
                &p,
                row.left_center() + vec2(86., -12.),
                self.t("Your queue is empty", "Очередь пуста"),
                17.,
                "semibold",
                FG,
            );
            title(
                &p,
                row.left_center() + vec2(86., 14.),
                if w < 760. {
                    self.t(
                        "Add a link to play next.",
                        "Добавьте ссылку на следующее видео.",
                    )
                } else {
                    self.t(
                        "Add videos to play them one after another.",
                        "Добавьте видео, чтобы смотреть их одно за другим.",
                    )
                },
                w - 295.,
                14.,
                "body",
                SUB,
            );
            let b = Rect::from_center_size(row.right_center() - vec2(105., 0.), vec2(166., 40.));
            p.rect_filled(
                b,
                10,
                if add.hovered() {
                    Color32::from_rgb(35, 67, 89)
                } else {
                    Color32::from_rgb(25, 46, 63)
                },
            );
            SvgIcon::Plus.image(19., HI).paint_at(
                ui,
                Rect::from_center_size(b.left_center() + vec2(23., 0.), Vec2::splat(19.)),
            );
            label(
                &p,
                b.left_center() + vec2(41., 0.),
                self.t("Add video", "Добавить видео"),
                14.,
                "semibold",
                HI,
            );
            if add.clicked() {
                self.open_library(tab);
            }
            return 126.;
        }
        let name = if q {
            self.t("Up next", "На очереди")
        } else {
            self.t("Watch later", "Смотреть позже")
        };
        label(&p, o + vec2(0., 43.), name, 22., "bold", FG);
        let right = hit(ui, rect(o, w - 155., 23., 155., 42.), ("all", q));
        let color = if right.hovered() { FG } else { HI };
        p.text(
            o + vec2(w - 29., 44.),
            Align2::RIGHT_CENTER,
            if q {
                self.t("Full queue", "Вся очередь")
            } else {
                self.t("View all", "Показать все")
            },
            font(14.5, "semibold"),
            color,
        );
        path(
            &p,
            o + vec2(w - 14., 44.),
            &[(0., -5.), (5., 0.), (0., 5.)],
            color,
        );
        if right.clicked() {
            self.open_library(tab);
        }
        let mut count = if self.lang() == Language::Ru {
            format!("{total} видео")
        } else {
            format!("{total} video{}", if total == 1 { "" } else { "s" })
        };
        if q {
            let mut seconds = 0.;
            for url in &self.storage.queue {
                let d = self.storage.info(url).duration;
                if d <= 0. {
                    seconds = 0.;
                    break;
                }
                seconds += d;
            }
            if seconds > 0. {
                let min = (seconds / 60.).ceil() as u64;
                count.push_str("  ·  ");
                if min >= 60 {
                    count.push_str(&format!("{} {} ", min / 60, self.t("h", "ч")));
                }
                count.push_str(&format!("{} {}", min % 60, self.t("min", "мин")));
            }
        }
        label(
            &p,
            o + vec2(
                p.layout_no_wrap(name.into(), font(22., "bold"), FG)
                    .size()
                    .x
                    + 16.,
                44.,
            ),
            &count,
            14.,
            "body",
            SUB,
        );
        let horizontal = items.len() <= 2;
        let columns = if horizontal {
            if w < 860. { 1 } else { items.len() }
        } else if w < 800. {
            2
        } else {
            items.len()
        };
        let cw = (w + 16.) / columns as f32 - 16.;
        let ch = if horizontal { 108. } else { cw * 9. / 16. };
        let stride = if horizontal { ch + 12. } else { ch + 74. };
        let rows = items.len().div_ceil(columns);
        for (i, url) in items.iter().enumerate() {
            let origin = o + vec2(
                (cw + 16.) * (i % columns) as f32,
                72. + stride * (i / columns) as f32,
            );
            let info = self.storage.info(url);
            let tex = self
                .covers
                .get(ui.ctx(), url, self.storage.media.contains_key(url));
            let (r, text_at, text_w, more_at, click_area) = if horizontal {
                let row = rect(origin, 0., 0., cw, ch);
                let hover = ui.rect_contains_pointer(row);
                p.rect_filled(row, 14, if hover { CARD } else { SURFACE_CARD });
                (
                    rect(origin, 12., 12., 149., 84.),
                    origin + vec2(180., 41.),
                    cw - 242.,
                    row.right_center() - vec2(28., 0.),
                    rect(origin, 0., 0., cw - 49., ch),
                )
            } else {
                (
                    rect(origin, 0., 0., cw, ch),
                    origin + vec2(0., ch + 22.),
                    cw - 31.,
                    origin + vec2(cw - 14., ch + 22.),
                    rect(origin, 0., 0., cw, ch),
                )
            };
            cover(ui, r, tex.as_ref(), false);
            let resp = hit(ui, click_area, ("card", q, i));
            if resp.hovered() {
                p.rect_stroke(r, 11, Stroke::new(1.5_f32, HI), StrokeKind::Inside);
                p.circle_filled(r.center(), 20., with_alpha(BG_VOID, 180));
                play(&p, r.center(), 8., FG);
            }
            if info.duration > 0. {
                let time = format_time(info.duration);
                let size = vec2(
                    p.layout_no_wrap(time.clone(), font(12.5, "semibold"), FG)
                        .size()
                        .x
                        + 14.,
                    22.,
                );
                let badge = Rect::from_min_size(r.max - size - vec2(8., 8.), size);
                p.rect_filled(badge, 5, Color32::from_rgb(12, 16, 22));
                p.text(
                    badge.center(),
                    Align2::CENTER_CENTER,
                    time,
                    font(12.5, "semibold"),
                    FG,
                );
            }
            title(
                &p,
                text_at,
                &clean_display_text(&info.title),
                text_w,
                16.,
                "semibold",
                FG,
            );
            let mut meta = self.service(url).to_owned();
            if horizontal && !info.author.is_empty() {
                meta.push_str("   ·   ");
                meta.push_str(&info.author);
            }
            title(
                &p,
                text_at + vec2(0., 25.),
                &meta,
                text_w,
                13.5,
                "body",
                SUB,
            );
            let dots = hit(
                ui,
                Rect::from_center_size(more_at, Vec2::splat(28.)),
                ("more", q, i),
            );
            if dots.hovered() {
                p.rect_filled(dots.rect, 8, EDGE);
            }
            for k in -1..=1 {
                p.circle_filled(
                    more_at + vec2(5. * k as f32, 0.),
                    1.5,
                    if dots.hovered() { HI } else { SUB },
                );
            }
            let clicked = if horizontal {
                resp.on_hover_text(&info.title).clicked()
            } else {
                let title_click = hit(
                    ui,
                    rect(origin, 0., ch + 4., cw - 30., 40.),
                    ("title", q, i),
                )
                .on_hover_text(&info.title);
                resp.clicked() || title_click.clicked()
            };
            if clicked {
                if q {
                    self.storage.queue.remove(i);
                    self.storage.save();
                }
                self.play_url(url.clone(), None);
                break;
            }
            let id = dots.id.with("actions");
            if dots.clicked() {
                ui.memory_mut(|m| m.toggle_popup(id));
            }
            let mut changed = false;
            egui::popup_above_or_below_widget(
                ui,
                id,
                &dots,
                if ui.ctx().screen_rect().bottom() - dots.rect.bottom() < 130. {
                    egui::AboveOrBelow::Above
                } else {
                    egui::AboveOrBelow::Below
                },
                egui::PopupCloseBehavior::CloseOnClick,
                |ui| {
                    ui.set_width(202.);
                    ui.spacing_mut().item_spacing.y = 2.;
                    if menu_row(ui, self.t("Play next", "Смотреть следующим"), false, 1.).clicked()
                    {
                        if q {
                            self.storage.queue.remove(i);
                        }
                        self.storage.queue.push_front(url.clone());
                        changed = true;
                    }
                    if menu_row(
                        ui,
                        if q {
                            self.t("Watch later", "Смотреть позже")
                        } else {
                            self.t("Add to queue", "В очередь")
                        },
                        false,
                        1.,
                    )
                    .clicked()
                    {
                        self.submit(url, if q { Action::Later } else { Action::Queue });
                        changed = true;
                    }
                    if menu_row(ui, self.t("Remove", "Убрать"), false, 1.).clicked() {
                        if q {
                            self.storage.queue.remove(i);
                        } else {
                            self.storage.later.remove(i);
                        }
                        changed = true;
                    }
                },
            );
            if changed {
                self.storage.save();
                break;
            }
        }
        72. + rows as f32 * stride - if horizontal { 12. } else { 10. }
    }
}
