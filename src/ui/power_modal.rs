use super::controls::tip;
use crate::ui::symbols::{paint_power_icon, paint_restart_icon, paint_signout_icon};
use crate::ui::theme::*;
use crate::windows_os::power::{execute_power_action, PowerAction};
use egui::{Align2, Color32, Key, Order, Pos2, Rect, Sense, Ui, Vec2};

pub struct PowerModalState {
    pub open: bool,
    started: bool,
    pub has_pending_update: bool,
    pub selected: usize,
    pub last_error: Option<String>,
}

impl PowerModalState {
    pub fn new(has_pending_update: bool) -> Self {
        Self {
            open: false,
            started: false,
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
            ("Shut down", PowerAction::Shutdown, ACCENT_RED),
            ("Restart", PowerAction::Restart, accent_blue()),
            ("Sign out", PowerAction::SignOut, accent_violet()),
        ];
        if self.has_pending_update {
            opts.push((
                "Update and shut down",
                PowerAction::UpdateAndShutdown,
                rgb(255, 150, 70),
            ));
            opts.push((
                "Update and restart",
                PowerAction::UpdateAndRestart,
                ACCENT_GOLD,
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
        for (idx, key) in [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5]
            .into_iter()
            .take(count)
            .enumerate()
        {
            if ctx.input(|i| i.key_pressed(key)) {
                self.selected = idx;
            }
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
                    .rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(3, 5, 10, 150));
                if resp.clicked() {
                    self.open = false;
                }
            });

        let mut close_modal = false;
        egui::Area::new(egui::Id::new("swivl_power_card"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                // The pane takes on the colour of whatever is about to happen.
                let mood = opts[self.selected].2;
                panel_frame(mood)
                    .inner_margin(egui::Margin::symmetric(20, 20))
                    .show(ui, |ui| {
                        ui.set_width(400.0);
                        ui.spacing_mut().item_spacing = Vec2::ZERO;
                        let (head, _) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 30.0),
                            Sense::hover(),
                        );
                        ui.painter().text(
                            head.left_center() + Vec2::new(4.0, 0.0),
                            Align2::LEFT_CENTER,
                            "Power",
                            font_bold(21.0),
                            Color32::WHITE,
                        );
                        ui.add_space(12.0);

                        for (idx, (label, action, tint)) in opts.iter().enumerate() {
                            if idx == 3 {
                                // Update variants sit apart from the everyday three.
                                ui.add_space(8.0);
                            }
                            if power_card(ui, *action, label, *tint, idx == self.selected, idx) {
                                self.selected = idx;
                                self.trigger(*action);
                            }
                            ui.add_space(7.0);
                        }

                        if let Some(err) = &self.last_error {
                            ui.add_space(4.0);
                            ui.colored_label(ACCENT_RED, err);
                        }

                        ui.add_space(9.0);
                        let (row, _) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 22.0),
                            Sense::hover(),
                        );
                        let mut x = row.left() + 4.0;
                        for (keys, label) in [(&["↑", "↓"][..], "Select"), (&["Enter"], "Confirm")]
                        {
                            for key in keys {
                                x += paint_keycap(ui, Pos2::new(x, row.center().y), key, 1.0) + 3.0;
                            }
                            let label = line(ui, label, font(11.5), INK_DIM, 90.0);
                            let w = label.size().x;
                            ui.painter().galley(
                                Pos2::new(x + 3.0, row.center().y - label.size().y * 0.5 - 0.5),
                                label,
                                INK_DIM,
                            );
                            x += w + 19.0;
                        }
                        // Cancel is both a hint and something to click.
                        let label = line(ui, "Cancel", font(11.5), INK_DIM, 90.0);
                        let cancel = Rect::from_min_max(
                            Pos2::new(row.right() - label.size().x - 44.0, row.top() - 3.0),
                            Pos2::new(row.right(), row.bottom() + 3.0),
                        );
                        let resp =
                            ui.interact(cancel, ui.id().with("power_cancel"), Sense::click());
                        let lit = if resp.hovered() {
                            Color32::WHITE
                        } else {
                            INK_DIM
                        };
                        let w = paint_keycap(
                            ui,
                            Pos2::new(cancel.left() + 2.0, row.center().y),
                            "Esc",
                            1.0,
                        );
                        ui.painter().galley(
                            Pos2::new(
                                cancel.left() + w + 8.0,
                                row.center().y - label.size().y * 0.5 - 0.5,
                            ),
                            label,
                            lit,
                        );
                        tip(&resp, "Cancel power menu", "Esc");
                        close_modal = resp.clicked();
                    });
            });

        if close_modal {
            self.open = false;
        }
    }

    pub fn take_started(&mut self) -> bool {
        std::mem::take(&mut self.started)
    }
    fn trigger(&mut self, action: PowerAction) {
        if let Err(e) = execute_power_action(action) {
            self.last_error = Some(e);
        } else {
            self.started = true;
            self.open = false;
        }
    }
}

fn blurb(action: PowerAction) -> &'static str {
    match action {
        PowerAction::Shutdown => "Close everything and turn this PC off",
        PowerAction::Restart => "Close everything and start Windows again",
        PowerAction::SignOut => "End your session and return to the sign-in screen",
        PowerAction::UpdateAndShutdown => "Install pending updates, then turn off",
        PowerAction::UpdateAndRestart => "Install pending updates, then restart",
    }
}

/// One choice, drawn like a card on the deck: the selected one swells into a
/// lit hero in its own colour while the rest stay dark and quiet.
fn power_card(
    ui: &mut Ui,
    action: PowerAction,
    label: &str,
    tint: Color32,
    selected: bool,
    idx: usize,
) -> bool {
    let id = ui.id().with(("power_option", idx));
    let t = ui
        .ctx()
        .animate_bool_with_time(id.with("hero"), selected, 0.14);
    let (slot, resp) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), lerp(44.0, 70.0, t)),
        Sense::click(),
    );
    let hover = ui
        .ctx()
        .animate_bool_with_time(id.with("hover"), resp.hovered(), 0.1);
    let lit = (t + hover * 0.35).min(1.0);
    let rect = slot
        .expand2(Vec2::new(4.0 * t, 0.0))
        .translate(Vec2::new(0.0, -1.5 * t));

    let mut slab = Slab::new(rect, lerp(13.0, 17.0, t), rgb(20, 25, 40));
    slab.top = mix(rgb(28, 34, 52), tint, 0.04 + 0.4 * lit);
    slab.bottom = mix(rgb(12, 15, 26), tint, 0.02 + 0.2 * lit);
    slab.wash = Some((
        rect.left_center() + Vec2::new(34.0, 0.0),
        lerp(110.0, 330.0, t),
        fade(tint, 0.25 + 0.5 * lit),
    ));
    slab.rim_top = mix(
        Color32::from_white_alpha(40),
        mix(tint, Color32::WHITE, 0.55),
        lit,
    );
    slab.rim_bottom = fade(tint, 0.08 + 0.7 * lit);
    slab.thickness = 2.0 + 3.5 * t;
    slab.edge = mix(rgb(5, 7, 13), tint, 0.08 + 0.3 * t);
    slab.shadow = (8.0 + 20.0 * t, 3.0 + 8.0 * t, 0.35 + 0.3 * t);
    slab.glow = (t > 0.01).then(|| fade(tint, 0.6 * t));
    paint_slab(ui.painter(), &slab);

    let p = ui.painter();
    // The glyph sits in a lens that lights up with the card.
    let lens = Pos2::new(rect.left() + lerp(27.0, 36.0, t), rect.center().y);
    let radius = lerp(13.0, 19.0, t);
    p.circle_filled(
        lens,
        radius,
        fade(mix(tint, Color32::BLACK, 0.35), 0.25 + 0.55 * lit),
    );
    p.circle_stroke(
        lens,
        radius,
        egui::Stroke::new(
            1.2_f32,
            fade(mix(tint, Color32::WHITE, 0.3 * lit), 0.4 + 0.6 * lit),
        ),
    );
    let glyph = mix(mix(tint, INK_DIM, 0.35), Color32::WHITE, lit);
    let size = lerp(14.0, 19.0, t);
    match action {
        PowerAction::Shutdown | PowerAction::UpdateAndShutdown => {
            paint_power_icon(p, lens, size, glyph)
        }
        PowerAction::Restart | PowerAction::UpdateAndRestart => {
            paint_restart_icon(p, lens, size, glyph)
        }
        PowerAction::SignOut => paint_signout_icon(p, lens, size, glyph),
    }

    let x = lens.x + radius + lerp(12.0, 15.0, t);
    p.text(
        Pos2::new(x, rect.top() + lerp(rect.height() * 0.5 - 0.5, 25.0, t)),
        Align2::LEFT_CENTER,
        label,
        font_bold(lerp(14.0, 18.0, t).round()),
        mix(INK_DIM, Color32::WHITE, lit),
    );
    if t > 0.05 {
        p.text(
            Pos2::new(x, rect.top() + 47.0),
            Align2::LEFT_CENTER,
            blurb(action),
            font(12.5),
            fade(mix(INK_DIM, INK, 0.5), t),
        );
    }

    // Number key on resting cards; the hero shows what Enter will do.
    let key = if t > 0.5 {
        "Enter".to_string()
    } else {
        (idx + 1).to_string()
    };
    let key_w = if t > 0.5 { 40.0 } else { 22.0 };
    paint_keycap(
        ui,
        Pos2::new(
            rect.right() - 14.0 - key_w,
            rect.top() + lerp(rect.height() * 0.5, 25.0, t),
        ),
        &key,
        (0.55 + 0.45 * lit) * (1.0 - 2.0 * (t - 0.5).abs()).mul_add(-0.6, 1.0),
    );

    tip(&resp, label, &format!("{}", idx + 1));
    resp.clicked()
}
