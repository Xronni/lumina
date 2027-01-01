use super::*;
use ViewportCommand as Cmd;
pub(super) struct Restore {
    size: Vec2,
    pos: Option<Pos2>,
    maximized: bool,
    entered: Instant,
}
impl LuminaApp {
    pub(super) fn toggle_mini(&mut self, ctx: &egui::Context) {
        let send = |command| ctx.send_viewport_cmd(command);
        self.last_activity = Instant::now();
        self.drawer_open = false;
        self.set_popup(ActivePopup::None);
        if let Some(old) = self.mini.take() {
            send(Cmd::WindowLevel(WindowLevel::Normal));
            send(Cmd::Decorations(true));
            send(Cmd::MinInnerSize(Vec2::new(640., 400.)));
            send(Cmd::InnerSize(old.size));
            if let Some(pos) = old.pos {
                send(Cmd::OuterPosition(pos));
            }
            if old.maximized {
                send(Cmd::Maximized(true));
            }
            self.storage.save();
        } else {
            let old = ctx.input(|i| Restore {
                size: i.screen_rect().size(),
                pos: i.viewport().outer_rect.map(|r| r.min),
                maximized: i.viewport().maximized.unwrap_or(false),
                entered: Instant::now(),
            });
            if self.fullscreen {
                self.toggle_fullscreen(ctx);
            }
            if old.maximized {
                send(Cmd::Maximized(false));
            }
            let size = Vec2::from(self.storage.config.mini_size.unwrap_or([448., 252.]))
                .max(Vec2::new(320., 180.));
            self.mini = Some(old);
            send(Cmd::Minimized(false));
            send(Cmd::Decorations(false));
            send(Cmd::WindowLevel(WindowLevel::AlwaysOnTop));
            send(Cmd::MinInnerSize(Vec2::new(320., 180.)));
            send(Cmd::InnerSize(size));
            if let Some(monitor) = ctx.input(|i| i.viewport().monitor_size) {
                let p = self
                    .storage
                    .config
                    .mini_pos
                    .map(Pos2::from)
                    .unwrap_or_else(|| (monitor - size - Vec2::new(28., 62.)).to_pos2());
                send(Cmd::OuterPosition(p.clamp(
                    Pos2::ZERO,
                    (monitor - size).max(Vec2::ZERO).to_pos2(),
                )));
            }
        }
    }
    pub(super) fn sync_mini(&mut self, ctx: &egui::Context) {
        if let Some(old) = &self.mini {
            if self.show_home {
                self.toggle_mini(ctx);
                return;
            }
            if old.entered.elapsed() > Duration::from_millis(450) {
                ctx.input(|i| {
                    if let Some(r) = i.viewport().outer_rect {
                        self.storage.config.mini_pos = Some(r.min.into());
                    }
                    self.storage.config.mini_size = Some(i.screen_rect().size().into());
                });
            }
        } else if !self.show_home
            && self.storage.config.mini_on_minimize
            && ctx.input(|i| i.viewport().minimized == Some(true))
        {
            self.toggle_mini(ctx);
        }
    }
    pub(super) fn mini_hud(&mut self, ctx: &egui::Context, t: f32) {
        Area::new(Id::new("mini-controls"))
            .anchor(Align2::CENTER_BOTTOM, Vec2::new(0., -10.))
            .order(Order::Foreground)
            .show(ctx, |ui| {
                glass_popup_frame(t).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if svg_icon_button(ui, SvgIcon::Rewind, 28., 16., false, t, "−10 s")
                            .clicked()
                        {
                            self.player.seek_relative(-10.);
                        }
                        if svg_icon_button(
                            ui,
                            if self.player.state.is_paused {
                                SvgIcon::Play
                            } else {
                                SvgIcon::Pause
                            },
                            32.,
                            18.,
                            false,
                            t,
                            "Space",
                        )
                        .clicked()
                        {
                            self.player.toggle_pause();
                        }
                        if svg_icon_button(ui, SvgIcon::Forward, 28., 16., false, t, "+10 s")
                            .clicked()
                        {
                            self.player.seek_relative(10.);
                        }
                        if svg_icon_button(
                            ui,
                            if self.player.state.muted {
                                SvgIcon::VolumeMute
                            } else {
                                SvgIcon::Volume
                            },
                            28.,
                            16.,
                            false,
                            t,
                            "M",
                        )
                        .clicked()
                        {
                            self.player.toggle_mute();
                        }
                        if svg_icon_button(
                            ui,
                            SvgIcon::ExitFullscreen,
                            28.,
                            16.,
                            false,
                            t,
                            self.t("Restore (P)", "Развернуть (P)"),
                        )
                        .clicked()
                        {
                            self.toggle_mini(ctx);
                        }
                        if svg_icon_button(
                            ui,
                            SvgIcon::Close,
                            28.,
                            16.,
                            false,
                            t,
                            self.t("Close video", "Закрыть видео"),
                        )
                        .clicked()
                        {
                            self.close_video();
                            self.toggle_mini(ctx);
                        }
                    })
                });
            });
        Area::new(Id::new("mini-resize"))
            .anchor(Align2::RIGHT_BOTTOM, Vec2::ZERO)
            .order(Order::Foreground)
            .show(ctx, |ui| {
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(18.), Sense::drag());
                for l in [5., 10.] {
                    let end = r.max - Vec2::splat(4.);
                    ui.painter().line_segment(
                        [end - Vec2::new(l, 0.), end - Vec2::new(0., l)],
                        Stroke::new(1.5_f32, TEXT_SECONDARY),
                    );
                }
                if resp.hovered() {
                    ctx.set_cursor_icon(CursorIcon::ResizeNwSe);
                }
                if resp.drag_started() {
                    ctx.send_viewport_cmd(Cmd::BeginResize(egui::ResizeDirection::SouthEast));
                }
            });
    }
}
