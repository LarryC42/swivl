use egui::{Color32, CornerRadius, RichText, Stroke, TextureHandle, Ui, Vec2};

pub const CARD_HEIGHT: f32 = 64.0;

pub fn paint_badge(ui: &mut Ui, text: &str, bg: Color32, fg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(10.5).strong().color(fg));
        });
}

pub fn card_frame(selected: bool) -> egui::Frame {
    let fill = if selected {
        Color32::from_rgb(38, 46, 66)
    } else {
        Color32::from_rgb(26, 29, 38)
    };
    let stroke = if selected {
        Stroke::new(1.5_f32, Color32::from_rgb(100, 160, 255))
    } else {
        Stroke::new(1.0_f32, Color32::from_rgb(44, 49, 64))
    };

    egui::Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(12, 8))
}

pub fn paint_icon(ui: &mut Ui, tex: Option<&TextureHandle>, fallback_label: &str) {
    let size = Vec2::splat(36.0);
    if let Some(tex) = tex {
        ui.add(egui::Image::new(tex).fit_to_exact_size(size).corner_radius(6.0));
    } else {
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        ui.painter()
            .rect_filled(rect, 6.0, Color32::from_rgb(48, 54, 72));
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            fallback_label,
            egui::FontId::proportional(13.0),
            Color32::from_rgb(180, 195, 225),
        );
    }
}
