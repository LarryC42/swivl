use crate::ui::symbols::{paint_power_icon, paint_restart_icon, paint_signout_icon};
use crate::ui::theme::{paint_3d_pill, ACCENT_CYAN, ACCENT_RED};
use crate::windows_os::power::{execute_power_action, PowerAction};
use egui::{Align2, Color32, CornerRadius, FontId, Key, Order, Pos2, RichText, Sense, Stroke, Ui, Vec2};

pub struct PowerModalState {
    pub open: bool,
    pub has_pending_update: bool,
    pub selected: usize,
    pub last_error: Option<String>,
}

impl PowerModalState {
    pub fn new(has_pending_update: bool) -> Self {
        Self {
            open: false,
            has_pending_update,
            selected: 1, // Middle option: Restart
            last_error: None,
        }
    }

    pub fn toggle(&mut self) {
        self.open = !self.open;
        if self.open {
            self.selected = 1; // Always start with Restart selected
            self.last_error = None;
        }
    }

    fn options(&self) -> Vec<(&'static str, PowerAction, Color32)> {
        let mut opts = vec![
            ("Shut down", PowerAction::Shutdown, Color32::from_rgb(175, 48, 56)),
            ("Restart", PowerAction::Restart, Color32::from_rgb(44, 102, 198)),
            ("Sign out", PowerAction::SignOut, Color32::from_rgb(66, 78, 106)),
        ];
        if self.has_pending_update {
            opts.push((
                "Update and shut down",
                PowerAction::UpdateAndShutdown,
                Color32::from_rgb(192, 104, 34),
            ));
            opts.push((
                "Update and restart",
                PowerAction::UpdateAndRestart,
                Color32::from_rgb(196, 126, 36),
            ));
        }
        opts
    }

    pub fn show(&mut self, ctx: &egui::Context) {
        if !self.open {
            return;
        }

        let opts = self.options();
        let count = opts.len();
        if self.selected >= count {
            self.selected = 1.min(count.saturating_sub(1));
        }

        if ctx.input(|i| i.key_pressed(Key::ArrowUp) || i.key_pressed(Key::ArrowLeft)) {
            self.selected = self.selected.saturating_sub(1);
        }
        if ctx.input(|i| i.key_pressed(Key::ArrowDown) || i.key_pressed(Key::ArrowRight)) {
            self.selected = (self.selected + 1).min(count.saturating_sub(1));
        }
        if ctx.input(|i| i.key_pressed(Key::Enter)) {
            let action = opts[self.selected].1;
            self.trigger(action);
        }

        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("swivl_power_scrim"))
            .order(Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter()
                    .rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(4, 7, 14, 185));
                if resp.clicked() {
                    self.open = false;
                }
            });

        let mut close_modal = false;
        egui::Area::new(egui::Id::new("swivl_power_card"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(Color32::from_rgb(16, 20, 34))
                    .stroke(Stroke::new(
                        1.2_f32,
                        Color32::from_rgba_unmultiplied(ACCENT_RED.r(), ACCENT_RED.g(), ACCENT_RED.b(), 120),
                    ))
                    .corner_radius(CornerRadius::same(16))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 14],
                        blur: 36,
                        spread: 4,
                        color: Color32::from_rgba_unmultiplied(0, 0, 0, 205),
                    })
                    .inner_margin(egui::Margin::symmetric(22, 20))
                    .show(ui, |ui| {
                        ui.set_width(340.0);
                        ui.label(
                            RichText::new("POWER & SESSION")
                                .size(17.0)
                                .strong()
                                .color(Color32::WHITE),
                        );
                        ui.label(
                            RichText::new("Use ↑/↓ to select, Enter to confirm, Esc to cancel")
                                .size(11.5)
                                .color(Color32::from_rgb(155, 170, 200)),
                        );
                        ui.add_space(12.0);

                        for (idx, (label, action, fill)) in opts.iter().enumerate() {
                            if idx == 3 {
                                ui.add_space(4.0);
                                ui.separator();
                                ui.add_space(4.0);
                            }
                            let is_selected = idx == self.selected;
                            if power_3d_button(ui, *action, label, *fill, is_selected) {
                                self.selected = idx;
                                self.trigger(*action);
                            }
                            ui.add_space(6.0);
                        }

                        if let Some(err) = &self.last_error {
                            ui.add_space(4.0);
                            ui.colored_label(Color32::LIGHT_RED, err);
                        }

                        ui.add_space(6.0);
                        let (rect, resp) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 32.0),
                            Sense::click(),
                        );
                        paint_3d_pill(
                            ui.painter(),
                            rect,
                            Color32::from_rgb(28, 34, 52),
                            Color32::from_rgba_unmultiplied(120, 145, 195, 90),
                            resp.hovered(),
                            9.0,
                        );
                        ui.painter().text(
                            rect.center(),
                            Align2::CENTER_CENTER,
                            "Cancel  (Esc)",
                            FontId::proportional(12.5),
                            Color32::from_rgb(205, 215, 235),
                        );
                        if resp.clicked() {
                            close_modal = true;
                        }
                    });
            });

        if close_modal {
            self.open = false;
        }
    }

    fn trigger(&mut self, action: PowerAction) {
        if let Err(e) = execute_power_action(action) {
            self.last_error = Some(e);
        }
    }
}

fn power_3d_button(
    ui: &mut Ui,
    action: PowerAction,
    label: &str,
    fill: Color32,
    selected: bool,
) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 40.0), Sense::click());
    let hovered = resp.hovered();
    let elevated = selected || hovered;
    let draw_rect = rect.translate(Vec2::new(0.0, if elevated { -1.5 } else { 0.0 }));

    let border = if selected {
        ACCENT_CYAN
    } else if hovered {
        Color32::from_rgba_unmultiplied(255, 255, 255, 160)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 50)
    };

    if selected {
        ui.painter().rect_filled(
            draw_rect.expand(3.0),
            12.0,
            Color32::from_rgba_unmultiplied(fill.r(), fill.g(), fill.b(), 65),
        );
    }

    paint_3d_pill(ui.painter(), draw_rect, fill, border, elevated, 10.0);

    let icon_center = Pos2::new(draw_rect.left() + 24.0, draw_rect.center().y);
    match action {
        PowerAction::Shutdown | PowerAction::UpdateAndShutdown => {
            paint_power_icon(ui.painter(), icon_center, 17.0, Color32::WHITE);
        }
        PowerAction::Restart | PowerAction::UpdateAndRestart => {
            paint_restart_icon(ui.painter(), icon_center, 17.0, Color32::WHITE);
        }
        PowerAction::SignOut => {
            paint_signout_icon(ui.painter(), icon_center, 17.0, Color32::WHITE);
        }
    }
    ui.painter().text(
        draw_rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(14.0),
        Color32::WHITE,
    );

    resp.clicked()
}
