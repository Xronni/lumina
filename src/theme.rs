use egui::{
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Pos2, Rect, Response,
    Sense, Stroke, StrokeKind, Ui, Vec2,
};

use crate::icons::SvgIcon;
use crate::player::PlaybackState;
use crate::ytdlp::format_time;

// Antigravity-inspired deep obsidian & dark-blue palette
pub const BG_VOID: Color32 = Color32::from_rgb(9, 11, 16);
pub const SURFACE_CARD: Color32 = Color32::from_rgb(15, 18, 26); // #0F121A elevated composer / card
pub const GLASS_BG: Color32 = Color32::from_rgba_premultiplied(10, 13, 20, 224);
pub const GLASS_BORDER: Color32 = Color32::from_rgb(49, 58, 72);

// Dark-blue luminous accents
pub const ACCENT: Color32 = Color32::from_rgb(56, 189, 248); // #38BDF8 ice sky-blue
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(125, 211, 252); // #7DD3FC soft frost blue

pub const SPONSOR_AMBER: Color32 = Color32::from_rgb(251, 191, 36);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(236, 242, 252);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(142, 155, 178);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(148, 160, 179);
pub const DANGER: Color32 = Color32::from_rgb(248, 113, 113);
pub const SUCCESS: Color32 = Color32::from_rgb(52, 211, 153);

static GOOGLE_SANS_FLEX: &[u8] = include_bytes!("../assets/fonts/GoogleSansFlex.ttf");
static NOTO_EMOJI: &[u8] = include_bytes!("../assets/fonts/NotoEmoji.ttf");

/// Install SVG image loaders and configure Google Sans Flex + Cyrillic fallback + Antigravity visuals.
pub fn configure_fonts_and_style(ctx: &egui::Context) {
    egui_extras::install_image_loaders(ctx);

    let mut fonts = FontDefinitions::default();

    // Primary font: Google Sans Flex (embedded)
    fonts.font_data.insert(
        "google_sans_flex".into(),
        FontData::from_static(GOOGLE_SANS_FLEX).into(),
    );
    // Full vector emoji font (monochrome outlines, renders cleanly in egui/ab_glyph)
    fonts.font_data.insert(
        "noto_emoji_full".into(),
        FontData::from_static(NOTO_EMOJI).into(),
    );

    let prop = fonts.families.entry(FontFamily::Proportional).or_default();
    prop.insert(0, "google_sans_flex".into());

    // Clean Cyrillic fallback for any glyphs outside Google Sans Flex variable subset
    let mut insert_idx = 1;
    let cyrillic_fallbacks = [
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/ubuntu/UbuntuSans[wdth,wght].ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ];
    for path in cyrillic_fallbacks {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("lumina_cyrillic".into(), FontData::from_owned(bytes).into());
            prop.insert(insert_idx, "lumina_cyrillic".into());
            insert_idx += 1;
            break;
        }
    }

    // Vector emoji fallback (replaces hollow □ tofu boxes in YouTube/web titles)
    prop.insert(insert_idx, "noto_emoji_full".into());
    insert_idx += 1;

    // Optional system symbol fonts for dingbats / geometric symbols
    for (idx, path) in [
        "/usr/share/fonts/truetype/noto/NotoSansSymbols2-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansSymbols-Regular.ttf",
    ]
    .iter()
    .enumerate()
    {
        if let Ok(bytes) = std::fs::read(path) {
            let key = format!("lumina_symbols_{idx}");
            fonts
                .font_data
                .insert(key.clone(), FontData::from_owned(bytes).into());
            prop.insert(insert_idx, key);
            insert_idx += 1;
        }
    }

    let mono_candidates = [
        "/usr/share/fonts/truetype/noto/NotoSansMono-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
    ];
    for path in mono_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("lumina_mono".into(), FontData::from_owned(bytes).into());
            fonts
                .families
                .entry(FontFamily::Monospace)
                .or_default()
                .insert(0, "lumina_mono".into());
            break;
        }
    }

    for (name, data) in [
        (
            "body",
            &include_bytes!("../assets/fonts/NotoSans-Regular.ttf")[..],
        ),
        (
            "medium",
            &include_bytes!("../assets/fonts/NotoSans-Medium.ttf")[..],
        ),
        (
            "semibold",
            &include_bytes!("../assets/fonts/NotoSans-SemiBold.ttf")[..],
        ),
        (
            "bold",
            &include_bytes!("../assets/fonts/NotoSans-Bold.ttf")[..],
        ),
    ] {
        fonts
            .font_data
            .insert(name.into(), FontData::from_static(data).into());
        let mut family = fonts.families[&FontFamily::Proportional].clone();
        family.insert(0, name.into());
        fonts.families.insert(FontFamily::Name(name.into()), family);
    }
    ctx.set_fonts(fonts);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(10.0, 6.0);
    style.interaction.tooltip_delay = 0.28;
    // Prevent labels from being highlighted/selected like raw HTML text
    style.interaction.selectable_labels = false;

    let mut v = egui::Visuals::dark();
    v.window_fill = Color32::from_rgb(22, 29, 40);
    v.panel_fill = BG_VOID;
    v.window_corner_radius = CornerRadius::same(16);
    v.window_stroke = Stroke::new(1.0_f32, GLASS_BORDER);
    v.widgets.noninteractive.bg_fill = SURFACE_CARD;
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    v.widgets.inactive.bg_fill = Color32::from_rgba_unmultiplied(148, 197, 255, 8);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    v.widgets.inactive.corner_radius = CornerRadius::same(10);
    v.widgets.hovered.bg_fill = Color32::from_rgba_unmultiplied(56, 189, 248, 22);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    v.widgets.hovered.corner_radius = CornerRadius::same(10);
    v.widgets.active.bg_fill = Color32::from_rgba_unmultiplied(56, 189, 248, 52);
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    v.widgets.active.corner_radius = CornerRadius::same(10);
    v.selection.bg_fill = Color32::from_rgba_unmultiplied(56, 189, 248, 70);
    v.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    style.visuals = v;

    ctx.set_style(style);
}

pub fn with_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// Smooth cubic ease-out for soft, natural UI transitions.
pub fn ease_out_cubic(t: f32) -> f32 {
    let clamped = t.clamp(0.0, 1.0);
    1.0 - (1.0 - clamped).powi(3)
}

/// Smoothly interpolate between two colors.
pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgba_unmultiplied(
        egui::lerp(a.r() as f32..=b.r() as f32, t) as u8,
        egui::lerp(a.g() as f32..=b.g() as f32, t) as u8,
        egui::lerp(a.b() as f32..=b.b() as f32, t) as u8,
        egui::lerp(a.a() as f32..=b.a() as f32, t) as u8,
    )
}

/// Smoothly animated SVG icon button with subtle hover lift & dark-blue active glow.
pub fn svg_icon_button(
    ui: &mut Ui,
    icon: SvgIcon,
    box_size: f32,
    icon_size: f32,
    active: bool,
    alpha: f32,
    tooltip: &str,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(box_size), Sense::click());

    let hover_t = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.14);
    let active_t = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("act"), active, 0.16);

    if ui.is_rect_visible(rect) {
        let pressed = resp.is_pointer_button_down_on();
        let bg_alpha = if pressed {
            58.0
        } else {
            (hover_t * 20.0 + active_t * 32.0).min(46.0)
        };

        if bg_alpha > 0.5 {
            let bg_col = if active_t > 0.2 || pressed {
                with_alpha(ACCENT, (bg_alpha * alpha) as u8)
            } else {
                with_alpha(ACCENT_SOFT, (bg_alpha * alpha) as u8)
            };
            ui.painter()
                .rect_filled(rect, CornerRadius::same((box_size * 0.32) as u8), bg_col);
        }

        if active_t > 0.05 {
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same((box_size * 0.32) as u8),
                Stroke::new(1.0_f32, with_alpha(ACCENT, (90.0 * active_t * alpha) as u8)),
                StrokeKind::Inside,
            );
        }

        let tint_base = if active {
            ACCENT_SOFT
        } else if hover_t > 0.5 {
            Color32::WHITE
        } else {
            TEXT_PRIMARY
        };
        let tint = with_alpha(tint_base, (255.0 * alpha) as u8);
        // Keep thin horizontal strokes aligned to the pixel grid during hover.
        let scale = if matches!(icon, SvgIcon::Minimize | SvgIcon::Queue) {
            1.0
        } else if pressed {
            0.92
        } else {
            1.0 + hover_t * 0.05
        };
        let img_rect = Rect::from_center_size(rect.center(), Vec2::splat(icon_size * scale));
        icon.image(icon_size * scale, tint).paint_at(ui, img_rect);
    }

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.on_hover_text(tooltip)
}

/// Sleek animated iOS/Antigravity toggle switch row (high contrast, smooth cubic slide).
pub fn toggle_switch_row(ui: &mut Ui, label: &str, value: &mut bool, alpha: f32) -> bool {
    let desired = Vec2::new(ui.available_width(), 38.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let mut changed = false;
    if resp.clicked() {
        *value = !*value;
        changed = true;
    }

    let on_t = ease_out_cubic(
        ui.ctx()
            .animate_bool_with_time(resp.id.with("on"), *value, 0.16),
    );
    let hov_t = ease_out_cubic(ui.ctx().animate_bool_with_time(
        resp.id.with("hv"),
        resp.hovered(),
        0.14,
    ));

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if hov_t > 0.02 {
            painter.rect_filled(
                rect,
                CornerRadius::same(8),
                with_alpha(ACCENT_SOFT, (14.0 * hov_t * alpha) as u8),
            );
        }

        // Label aligned cleanly on left
        painter.text(
            Pos2::new(rect.min.x + 5.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            FontId::new(13.5, FontFamily::Name("medium".into())),
            with_alpha(TEXT_PRIMARY, (255.0 * alpha) as u8),
        );

        // Toggle pill on right
        let pill_w = 34.0;
        let pill_h = 18.0;
        let pill_rect = Rect::from_center_size(
            Pos2::new(rect.max.x - pill_w * 0.5 - 5.0, rect.center().y),
            Vec2::new(pill_w, pill_h),
        );
        let track_col = lerp_color(
            Color32::from_rgba_unmultiplied(38, 45, 62, (255.0 * alpha) as u8),
            Color32::from_rgba_unmultiplied(56, 189, 248, (255.0 * alpha) as u8),
            on_t,
        );
        painter.rect_filled(pill_rect, CornerRadius::same(9), track_col);
        painter.rect_stroke(
            pill_rect,
            CornerRadius::same(9),
            Stroke::new(
                1.0_f32,
                lerp_color(
                    with_alpha(Color32::WHITE, (28.0 * alpha) as u8),
                    with_alpha(ACCENT_SOFT, (140.0 * alpha) as u8),
                    on_t,
                ),
            ),
            StrokeKind::Inside,
        );

        let thumb_x = egui::lerp((pill_rect.min.x + 9.0)..=(pill_rect.max.x - 9.0), on_t);
        painter.circle_filled(
            Pos2::new(thumb_x, pill_rect.center().y),
            6.5,
            with_alpha(Color32::WHITE, (255.0 * alpha) as u8),
        );
    }

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    changed
}

/// Cinematic animated seekbar with sky-blue progress fill, buffered cache, SponsorBlock segments & hover timestamp pill.
pub fn cinematic_seekbar(
    ui: &mut Ui,
    state: &PlaybackState,
    preview: &mut crate::media::Preview,
    alpha: f32,
) -> Option<f64> {
    let (time_pos, duration, cache_end) = (state.time_pos, state.duration, state.cache_end);
    let (chapters, sponsors) = (&state.chapters, &state.sponsors);
    let desired = Vec2::new(ui.available_width(), 22.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click_and_drag());

    let hover_t = ui
        .ctx()
        .animate_bool_with_time(resp.id, resp.hovered() || resp.dragged(), 0.14);

    let bar_h = egui::lerp(3.5..=7.0, hover_t);
    let cy = rect.center().y;
    let track = Rect::from_min_max(
        Pos2::new(rect.min.x, cy - bar_h * 0.5),
        Pos2::new(rect.max.x, cy + bar_h * 0.5),
    );

    let frac = if duration > 0.01 {
        (time_pos / duration).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let cache_frac = if duration > 0.01 {
        (cache_end / duration).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };

    let mut seek_to = None;
    if (resp.clicked() || resp.dragged())
        && duration > 0.01
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let f = ((pos.x - track.min.x) / track.width()).clamp(0.0, 1.0);
        seek_to = Some(f as f64 * duration);
    }

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let rad = CornerRadius::same((bar_h * 0.5) as u8);

        painter.rect_filled(track, rad, with_alpha(Color32::WHITE, (32.0 * alpha) as u8));

        if cache_frac > 0.002 {
            let cache_rect = Rect::from_min_max(
                track.min,
                Pos2::new(track.min.x + track.width() * cache_frac, track.max.y),
            );
            painter.rect_filled(
                cache_rect,
                rad,
                with_alpha(ACCENT_SOFT, (52.0 * alpha) as u8),
            );
        }

        if duration > 0.01 && !chapters.is_empty() {
            for (i, ch) in chapters.iter().enumerate() {
                let start_f = (ch.time / duration).clamp(0.0, 1.0) as f32;
                let end_t = chapters.get(i + 1).map(|n| n.time).unwrap_or(duration);
                let end_f = (end_t / duration).clamp(0.0, 1.0) as f32;

                if ch.is_sponsor && end_f > start_f {
                    let seg = Rect::from_min_max(
                        Pos2::new(track.min.x + track.width() * start_f, track.min.y),
                        Pos2::new(track.min.x + track.width() * end_f, track.max.y),
                    );
                    painter.rect_filled(
                        seg,
                        CornerRadius::ZERO,
                        with_alpha(SPONSOR_AMBER, (215.0 * alpha) as u8),
                    );
                } else if start_f > 0.005 {
                    let x = track.min.x + track.width() * start_f;
                    painter.line_segment(
                        [Pos2::new(x, track.min.y), Pos2::new(x, track.max.y)],
                        Stroke::new(1.5_f32, with_alpha(BG_VOID, (200.0 * alpha) as u8)),
                    );
                }
            }
        }

        let active_frac = if let Some(target) = seek_to {
            (target / duration).clamp(0.0, 1.0) as f32
        } else {
            frac
        };

        if active_frac > 0.001 {
            let fill = Rect::from_min_max(
                track.min,
                Pos2::new(track.min.x + track.width() * active_frac, track.max.y),
            );
            painter.rect_filled(fill, rad, with_alpha(ACCENT, (255.0 * alpha) as u8));
        }

        if duration > 0.01 {
            for &(a, b) in sponsors {
                let x = |t: f64| track.left() + track.width() * (t / duration).clamp(0., 1.) as f32;
                painter.rect_filled(
                    Rect::from_min_max(
                        Pos2::new(x(a), track.top()),
                        Pos2::new(x(b), track.bottom()),
                    ),
                    0,
                    SPONSOR_AMBER,
                );
            }
            for ch in chapters.iter().filter(|c| c.time > 0. && c.time < duration) {
                let x = track.left() + track.width() * (ch.time / duration) as f32;
                painter.line_segment(
                    [
                        Pos2::new(x, track.top() - 1.),
                        Pos2::new(x, track.bottom() + 1.),
                    ],
                    Stroke::new(2_f32, BG_VOID),
                );
            }
        }
        if hover_t > 0.02 {
            let thumb_x = track.min.x + track.width() * active_frac;
            let thumb_r = egui::lerp(0.0..=6.5, hover_t);
            painter.circle_filled(
                Pos2::new(thumb_x, cy),
                thumb_r + 3.5,
                with_alpha(ACCENT, (65.0 * hover_t * alpha) as u8),
            );
            painter.circle_filled(
                Pos2::new(thumb_x, cy),
                thumb_r,
                with_alpha(Color32::WHITE, (255.0 * alpha) as u8),
            );
        }

        if (resp.hovered() || resp.dragged())
            && duration > 0.01
            && let Some(pointer) = ui.input(|i| i.pointer.hover_pos())
        {
            let hf = ((pointer.x - track.min.x) / track.width()).clamp(0.0, 1.0);
            let hover_sec = hf as f64 * duration;
            let mut label = format_time(hover_sec);

            if let Some(ch) = chapters.iter().rev().find(|c| hover_sec >= c.time)
                && !ch.title.is_empty()
            {
                let short: String = ch.title.chars().take(28).collect();
                label = format!("{label}  ·  {short}");
            }

            let galley = painter.layout_no_wrap(
                label,
                FontId::proportional(11.5),
                with_alpha(Color32::WHITE, (245.0 * alpha) as u8),
            );
            let pad = Vec2::new(9.0, 4.5);
            let pill_size = galley.size() + pad * 2.0;
            let px = (pointer.x - pill_size.x * 0.5)
                .clamp(track.min.x, (track.max.x - pill_size.x).max(track.min.x));
            let pill_rect =
                Rect::from_min_size(Pos2::new(px, track.min.y - pill_size.y - 10.0), pill_size);

            let overlay = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                resp.id.with("preview"),
            ));
            let painter = &overlay;
            if let Some(tex) = preview.at(ui.ctx(), hover_sec) {
                let size = tex.size_vec2();
                let size = size * (204. / size.x).min(118. / size.y);
                let x = (pointer.x - size.x / 2.)
                    .clamp(track.left(), (track.right() - size.x).max(track.left()));
                let r = Rect::from_min_size(Pos2::new(x, pill_rect.top() - 6. - size.y), size);
                painter.rect_filled(r.expand(2.), 9, BG_VOID);
                painter.add(
                    egui::epaint::RectShape::filled(r, 7, Color32::WHITE)
                        .with_texture(tex.id(), Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.))),
                );
            }
            painter.rect_filled(
                pill_rect,
                CornerRadius::same(8),
                with_alpha(Color32::from_rgb(10, 13, 20), (238.0 * alpha) as u8),
            );
            painter.rect_stroke(
                pill_rect,
                CornerRadius::same(8),
                Stroke::new(1.0_f32, with_alpha(ACCENT_SOFT, (40.0 * alpha) as u8)),
                StrokeKind::Inside,
            );
            painter.galley(pill_rect.min + pad, galley, Color32::WHITE);
        }
    }

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    seek_to
}

/// Compact pill volume slider (0..=150%, turns amber above 100% boost).
pub fn volume_slider(ui: &mut Ui, volume: f64, muted: bool, alpha: f32) -> Option<f64> {
    let desired = Vec2::new(80.0, 22.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click_and_drag());

    let cy = rect.center().y;
    let track = Rect::from_min_max(
        Pos2::new(rect.min.x, cy - 2.2),
        Pos2::new(rect.max.x, cy + 2.2),
    );

    let mut new_vol = None;
    if (resp.clicked() || resp.dragged())
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let f = ((pos.x - track.min.x) / track.width()).clamp(0.0, 1.0);
        new_vol = Some((f * 150.0) as f64);
    }

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let display_vol = if muted {
            0.0
        } else {
            new_vol.unwrap_or(volume)
        };
        let frac = (display_vol / 150.0).clamp(0.0, 1.0) as f32;

        painter.rect_filled(
            track,
            CornerRadius::same(3),
            with_alpha(Color32::WHITE, (34.0 * alpha) as u8),
        );

        let notch_x = track.min.x + track.width() * (100.0 / 150.0);
        painter.line_segment(
            [
                Pos2::new(notch_x, track.min.y - 1.5),
                Pos2::new(notch_x, track.max.y + 1.5),
            ],
            Stroke::new(1.0_f32, with_alpha(Color32::WHITE, (55.0 * alpha) as u8)),
        );

        let fill_color = if display_vol > 102.0 {
            SPONSOR_AMBER
        } else {
            ACCENT_SOFT
        };

        if frac > 0.002 {
            let fill = Rect::from_min_max(
                track.min,
                Pos2::new(track.min.x + track.width() * frac, track.max.y),
            );
            painter.rect_filled(
                fill,
                CornerRadius::same(3),
                with_alpha(fill_color, (240.0 * alpha) as u8),
            );
        }

        if resp.hovered() || resp.dragged() {
            let tx = track.min.x + track.width() * frac;
            painter.circle_filled(
                Pos2::new(tx, cy),
                5.0,
                with_alpha(Color32::WHITE, (255.0 * alpha) as u8),
            );
        }
    }

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    new_vol
}
