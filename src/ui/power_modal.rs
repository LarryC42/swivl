use crate::windows_os::power::{execute_power_action, PowerAction};
use egui::{Color32, Key, RichText, Stroke, Ui};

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
            ("Shut down", PowerAction::Shutdown, Color32::from_rgb(200, 65, 65)),
            ("Restart", PowerAction::Restart, Color32::from_rgb(65, 130, 210)),
            ("Sign out", PowerAction::SignOut, Color32::from_rgb(90, 100, 125)),
        ];
        if self.has_pending_update {
            opts.push((
                "Update and shut down",
                PowerAction::UpdateAndShutdown,
                Color32::from_rgb(215, 125, 45),
            ));
            opts.push((
                "Update and restart",
                PowerAction::UpdateAndRestart,
                Color32::from_rgb(215, 145, 45),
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

        let mut close_modal = false;
        egui::Window::new("Power & Shutdown")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_min_width(320.0);
                ui.label(
                    RichText::new("Use ↑/↓ to select, Enter to confirm:")
                        .size(12.5)
                        .color(Color32::LIGHT_GRAY),
                );
                ui.add_space(8.0);

                for (idx, (label, action, fill)) in opts.iter().enumerate() {
                    if idx == 3 {
                        ui.separator();
                    }
                    let is_selected = idx == self.selected;
                    if power_button(ui, label, *fill, is_selected) {
                        self.selected = idx;
                        self.trigger(*action);
                    }
                }

                if let Some(err) = &self.last_error {
                    ui.add_space(6.0);
                    ui.colored_label(Color32::LIGHT_RED, err);
                }

                ui.add_space(8.0);
                if ui.button("Cancel (Esc)").clicked() {
                    close_modal = true;
                }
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

fn power_button(ui: &mut Ui, label: &str, fill: Color32, selected: bool) -> bool {
    let stroke = if selected {
        Stroke::new(2.0_f32, Color32::WHITE)
    } else {
        Stroke::NONE
    };
    ui.add_sized(
        [ui.available_width(), 34.0],
        egui::Button::new(RichText::new(label).strong().color(Color32::WHITE))
            .fill(fill)
            .stroke(stroke),
    )
    .clicked()
}
