use super::*;
use egui::{Response, vec2};
use home::{EDGE, FG, HI, SUB, font};

// Both panels share the right edge of the home content, not the window edge.
pub(super) fn panel(
    ctx: &egui::Context,
    home: bool,
    id: &str,
    width: f32,
    draw: impl FnOnce(&mut Ui, f32),
) -> Rect {
    let screen = ctx.screen_rect();
    let inset = if home {
        ((screen.width() - 1072.) / 2.).max(20.)
    } else {
        22.
    };
    let top = if home { 70. } else { 62. };
    let height = (screen.height() - top - 16.).max(160.);
    let width = width.min(screen.width() - inset * 2.);
    Area::new(Id::new(id))
        .order(Order::Foreground)
        .anchor(Align2::RIGHT_TOP, vec2(-inset, top))
        .default_size(vec2(width, height))
        .show(ctx, |ui| {
            Frame::NONE
                .fill(Color32::from_rgb(16, 21, 30))
                .inner_margin(18)
                .corner_radius(17)
                .stroke(Stroke::new(1_f32, GLASS_BORDER))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 10],
                    blur: 32,
                    spread: 1,
                    color: Color32::from_black_alpha(112),
                })
                .show(ui, |ui| {
                    ui.set_width(width - 38.);
                    ui.set_max_height(height - 38.);
                    ui.spacing_mut().item_spacing.y = 0.;
                    draw(ui, height - 38.);
                });
        })
        .response
        .rect
}
pub(super) fn heading(ui: &mut Ui, title: &str) -> bool {
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.), Sense::hover());
    ui.painter().text(
        row.left_center() + vec2(4., 0.),
        Align2::LEFT_CENTER,
        title,
        font(20., "bold"),
        FG,
    );
    let close = Rect::from_center_size(row.right_center() - vec2(15., 0.), vec2(30., 30.));
    let resp = ui
        .interact(close, ui.id().with("close"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    if resp.hovered() {
        ui.painter().rect_filled(close, 9, EDGE);
    }
    SvgIcon::Close
        .image(19., if resp.hovered() { FG } else { SUB })
        .paint_at(ui, close.shrink(5.5));
    resp.clicked()
}
pub(super) fn rule(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.), Sense::hover());
    ui.painter().rect_filled(r, 0, EDGE);
}
fn section(ui: &mut Ui, s: &str) {
    ui.add_space(10.);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 27.), Sense::hover());
    ui.painter().text(
        r.left_center() + vec2(5., 0.),
        Align2::LEFT_CENTER,
        s,
        font(12., "semibold"),
        HI,
    );
}
// Give the dropdown the actual value field as its anchor, including after scrolling.
fn choice<T: Copy + PartialEq>(
    ui: &mut Ui,
    name: &str,
    current: T,
    items: &[T],
    label: impl Fn(T) -> &'static str,
) -> Option<T> {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 44.), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let id = Id::new(("settings-choice", std::any::type_name::<T>()));
    if resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(id));
    }
    let open = ui.memory(|m| m.is_popup_open(id));
    let field = Rect::from_center_size(r.right_center() - vec2(105., 0.), vec2(200., 34.));
    let p = ui.painter();
    p.text(
        r.left_center() + vec2(5., 0.),
        Align2::LEFT_CENTER,
        name,
        font(14., "medium"),
        FG,
    );
    p.rect(
        field,
        9,
        Color32::from_rgb(25, 33, 45),
        Stroke::new(
            1_f32,
            if open {
                HI
            } else if resp.hovered() {
                SUB
            } else {
                Color32::from_rgb(48, 59, 75)
            },
        ),
        StrokeKind::Inside,
    );
    p.text(
        field.left_center() + vec2(12., 0.),
        Align2::LEFT_CENTER,
        label(current),
        font(13.5, "medium"),
        if open { HI } else { FG },
    );
    SvgIcon::ChevronDown
        .image(17., if open { HI } else { SUB })
        .paint_at(
            ui,
            Rect::from_center_size(field.right_center() - vec2(17., 0.), Vec2::splat(17.)),
        );
    if !open {
        return None;
    }
    if !ui.clip_rect().contains(field.center()) {
        ui.memory_mut(|m| m.close_popup());
        return None;
    }
    let screen = ui.ctx().screen_rect();
    let above = field.top() - screen.top();
    let below = screen.bottom() - field.bottom();
    let up = below < items.len() as f32 * 32. + 30. && above > below;
    let side = if up {
        egui::AboveOrBelow::Above
    } else {
        egui::AboveOrBelow::Below
    };
    let trigger = Response {
        rect: field.expand2(vec2(0., 5.)),
        ..resp
    };
    let mut value = None;
    egui::popup_above_or_below_widget(
        ui,
        id,
        &trigger,
        side,
        egui::PopupCloseBehavior::CloseOnClick,
        |ui| {
            ui.spacing_mut().item_spacing.y = 2.;
            let max_h = ((if up { above } else { below }) - 30.).max(34.);
            ui.set_max_height(max_h);
            ScrollArea::vertical().max_height(max_h).show(ui, |ui| {
                for &item in items {
                    if menu_row(ui, label(item), item == current, 1.).clicked() && item != current {
                        value = Some(item);
                    }
                }
            });
        },
    );
    value
}
pub(super) fn dismiss_choices(ctx: &egui::Context) {
    ctx.memory_mut(|m| {
        for ty in [
            std::any::type_name::<QualityPreset>(),
            std::any::type_name::<Language>(),
            std::any::type_name::<BrowserCookieSource>(),
        ] {
            if m.is_popup_open(Id::new(("settings-choice", ty))) {
                m.close_popup();
            }
        }
    });
}
impl LuminaApp {
    pub(super) fn settings(&mut self, ctx: &egui::Context) -> Rect {
        panel(ctx, self.show_home, "settings_popup", 420., |ui, h| {
            if heading(ui, self.t("Settings", "Настройки")) {
                self.set_popup(ActivePopup::None);
            }
            ui.add_space(8.);
            ScrollArea::vertical()
                .id_salt("settings-body")
                .max_height(h - 38.)
                .show(ui, |ui| {
                    let lang = self.lang();
                    section(ui, self.t("PLAYBACK", "ВОСПРОИЗВЕДЕНИЕ"));
                    if self.show_home
                        && let Some(q) = choice(
                            ui,
                            self.t("Video quality", "Качество видео"),
                            self.storage.config.quality,
                            &QualityPreset::ALL,
                            |q| q.long_label(lang),
                        )
                    {
                        self.switch_quality(q);
                    }
                    if toggle_switch_row(
                        ui,
                        self.t("Resume playback", "Продолжать с места остановки"),
                        &mut self.storage.config.resume_playback,
                        1.,
                    ) {
                        self.storage.save();
                    }
                    if toggle_switch_row(
                        ui,
                        self.t("Mini player on minimize", "Мини-плеер при сворачивании"),
                        &mut self.storage.config.mini_on_minimize,
                        1.,
                    ) {
                        self.storage.save();
                    }
                    if toggle_switch_row(
                        ui,
                        self.t(
                            "Skip sponsors · SponsorBlock",
                            "Пропуск интеграций · SponsorBlock",
                        ),
                        &mut self.storage.config.sponsorblock,
                        1.,
                    ) {
                        if self.storage.config.sponsorblock {
                            self.sponsor_rx =
                                self.current_url.as_deref().and_then(crate::media::sponsors);
                        } else {
                            self.sponsor_rx = None;
                            self.player.state.sponsors.clear();
                            self.undo = None;
                        }
                        self.storage.save();
                    }
                    ui.add_space(8.);
                    rule(ui);
                    section(ui, self.t("PERFORMANCE", "ПРОИЗВОДИТЕЛЬНОСТЬ"));
                    let low = toggle_switch_row(
                        ui,
                        self.t(
                            "Low VRAM · CPU, 30 MB cache",
                            "Экономия VRAM · CPU, кэш 30 МБ",
                        ),
                        &mut self.storage.config.low_vram,
                        1.,
                    );
                    let mut gpu = self.storage.config.hwdec && !self.storage.config.low_vram;
                    let hw = toggle_switch_row(
                        ui,
                        self.t("Hardware decoding (GPU)", "Аппаратное декодирование (GPU)"),
                        &mut gpu,
                        1.,
                    );
                    if hw {
                        self.storage.config.hwdec = gpu;
                        if gpu {
                            self.storage.config.low_vram = false;
                        }
                    }
                    if low || hw {
                        self.player.apply_performance_mode(
                            self.storage.config.hwdec,
                            self.storage.config.low_vram,
                        );
                        self.storage.save();
                    }
                    ui.add_space(8.);
                    rule(ui);
                    section(ui, self.t("GENERAL", "ОБЩИЕ"));
                    if let Some(l) = choice(
                        ui,
                        self.t("Language", "Язык интерфейса"),
                        lang,
                        &[Language::Ru, Language::En],
                        Language::label,
                    ) {
                        self.storage.config.language = l;
                        self.storage.save();
                    }
                    if let Some(src) = choice(
                        ui,
                        self.t("Browser cookies", "Cookies браузера"),
                        self.storage.config.cookies,
                        &BrowserCookieSource::ALL,
                        |src| src.label(lang),
                    ) {
                        self.storage.config.cookies = src;
                        self.storage.save();
                    }
                    ui.add_space(10.);
                    rule(ui);
                    ui.add_space(12.);
                    let (r, resp) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 18.), Sense::hover());
                    ui.painter().text(
                        r.left_center() + vec2(5., 0.),
                        Align2::LEFT_CENTER,
                        concat!("Lumina ", env!("CARGO_PKG_VERSION")),
                        font(12., "medium"),
                        SUB,
                    );
                    let binary = self.player.ytdl_path();
                    let status = if binary.is_some() {
                        self.t("yt-dlp available", "yt-dlp подключён")
                    } else {
                        self.t("yt-dlp not found", "yt-dlp не найден")
                    };
                    ui.painter().text(
                        r.right_center() - vec2(5., 0.),
                        Align2::RIGHT_CENTER,
                        status,
                        font(12., "body"),
                        SUB,
                    );
                    if let Some(path) = binary {
                        resp.on_hover_text(path);
                    }
                });
        })
    }
}
