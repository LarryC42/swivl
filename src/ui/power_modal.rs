use crate::windows_os::power::{execute_power_action, PowerAction};
use egui::{Color32, RichText, Ui};

pub struct PowerModalState {
    pub open: bool,
    pub has_pending_update: bool,
    pub last_error: Option<String>,
}

impl PowerModalState {
    pub fn new(has_pending_update: bool) -> Self {
        Self {
            open: false,
            has_pending_update,
            last_error: None,
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) {
        if !self.open {
            return;
        }

        let mut close_modal = false;
        egui::Window::new("Power & Shutdown")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_min_width(320.0);
                ui.label(
                    RichText::new("Choose a power action:")
                        .size(13.0)
                        .color(Color32::LIGHT_GRAY),
                );
                ui.add_space(8.0);

                if power_button(ui, "Shut down", Color32::from_rgb(200, 65, 65)) {
                    self.trigger(PowerAction::Shutdown);
                }
                if power_button(ui, "Restart", Color32::from_rgb(65, 130, 210)) {
                    self.trigger(PowerAction::Restart);
                }
                if power_button(ui, "Sign out", Color32::from_rgb(90, 100, 125)) {
                    self.trigger(PowerAction::SignOut);
                }

                if self.has_pending_update {
                    ui.separator();
                    if power_button(
                        ui,
                        "Update and shut down",
                        Color32::from_rgb(215, 125, 45),
                    ) {
                        self.trigger(PowerAction::UpdateAndShutdown);
                    }
                    if power_button(ui, "Update and restart", Color32::from_rgb(215, 145, 45)) {
                        self.trigger(PowerAction::UpdateAndRestart);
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

fn power_button(ui: &mut Ui, label: &str, fill: Color32) -> bool {
    ui.add_sized(
        [ui.available_width(), 34.0],
        egui::Button::new(RichText::new(label).strong().color(Color32::WHITE)).fill(fill),
    )
    .clicked()
}
