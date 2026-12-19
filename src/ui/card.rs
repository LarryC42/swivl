use crate::ui::theme::{darken, paint_radial_glow, ACCENT_BLUE, ACCENT_CYAN};
use egui::{Color32, CornerRadius, Pos2, Rect, Response, RichText, Sense, Stroke, TextureHandle, Ui, Vec2};

pub const CARD_HEIGHT: f32 = 72.0;

pub fn paint_badge(ui: &mut Ui, text: &str, bg: Color32, fg: Color32) {
    let inner_margin = egui::Margin::symmetric(7, 2);
    let resp = egui::Frame::new()
        .fill(bg)
        .stroke(Stroke::new(
            1.0_f32,
            Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), 105),
        ))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(inner_margin)
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(10.0).strong().color(fg));
        });

    // Subtle 3D top specular glint on badge
    let rect = resp.response.rect;
    ui.painter().line_segment(
        [
            Pos2::new(rect.left() + 4.0, rect.top() + 1.0),
            Pos2::new(rect.right() - 4.0, rect.top() + 1.0),
        ],
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 45)),
    );
}

/// Renders a 3D sculpted card with physical depth, bottom extrusion, specular top rim,
/// cast shadow, and glowing selection accent bar. Returns the card's interactive `Response`.
pub fn show_3d_card<R>(
    ui: &mut Ui,
    selected: bool,
    accent: Color32,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> (Response, R) {
    let available_w = ui.available_width();
    let card_size = Vec2::new(available_w, CARD_HEIGHT);
    let (outer_rect, response) = ui.allocate_exact_size(card_size, Sense::click());
    let hovered = response.hovered();

    // Physical lift when selected or hovered
    let lift_y = if selected {
        -2.0
    } else if hovered {
        -1.0
    } else {
        0.0
    };
    let rect = outer_rect
        .shrink2(Vec2::new(2.0, 4.0))
        .translate(Vec2::new(0.0, lift_y));
    let rounding = 12.0_f32;
    let painter = ui.painter();

    // 1. Multi-layer cast drop shadow (deeper when lifted)
    let shadow_drop = if selected { 7.0 } else if hovered { 5.0 } else { 3.5 };
    painter.rect_filled(
        rect.translate(Vec2::new(0.0, shadow_drop + 2.0)).expand(2.5),
        rounding + 3.0,
        Color32::from_rgba_unmultiplied(0, 0, 0, if selected { 115 } else { 65 }),
    );
    painter.rect_filled(
        rect.translate(Vec2::new(0.0, shadow_drop * 0.65)).expand(1.0),
        rounding + 1.0,
        Color32::from_rgba_unmultiplied(0, 0, 0, if selected { 135 } else { 85 }),
    );

    // Selected ambient underglow
    if selected {
        painter.rect_filled(
            rect.expand(2.5),
            rounding + 2.0,
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 32),
        );
    }

    // 2. 3D bottom extrusion slab (gives tactile machined thickness)
    let base_fill = if selected {
        Color32::from_rgb(31, 41, 66)
    } else if hovered {
        Color32::from_rgb(26, 33, 52)
    } else {
        Color32::from_rgb(20, 25, 39)
    };
    let extrusion_color = if selected {
        darken(accent, 0.35)
    } else {
        Color32::from_rgb(10, 13, 22)
    };
    painter.rect_filled(
        rect.translate(Vec2::new(0.0, 3.5)),
        rounding,
        extrusion_color,
    );

    // 3. Main card body
    painter.rect_filled(rect, rounding, base_fill);

    // 4. Upper-half studio glass sheen (top-lit 3D reflection)
    let sheen_rect = Rect::from_min_max(
        rect.min + Vec2::new(1.5, 1.0),
        Pos2::new(rect.max.x - 1.5, rect.min.y + rect.height() * 0.46),
    );
    painter.rect_filled(
        sheen_rect,
        (rounding - 1.5).max(4.0),
        Color32::from_rgba_unmultiplied(
            255,
            255,
            255,
            if selected {
                18
            } else if hovered {
                12
            } else {
                7
            },
        ),
    );

    // 5. Crisp 3D rim border
    let border_color = if selected {
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 220)
    } else if hovered {
        Color32::from_rgba_unmultiplied(130, 175, 255, 110)
    } else {
        Color32::from_rgba_unmultiplied(90, 115, 165, 55)
    };
    painter.rect_stroke(
        rect,
        rounding,
        Stroke::new(if selected { 1.4_f32 } else { 1.0_f32 }, border_color),
        egui::StrokeKind::Inside,
    );

    // 6. Top specular edge highlight
    painter.line_segment(
        [
            Pos2::new(rect.left() + rounding, rect.top() + 1.0),
            Pos2::new(rect.right() - rounding, rect.top() + 1.0),
        ],
        Stroke::new(
            1.0_f32,
            Color32::from_rgba_unmultiplied(255, 255, 255, if selected { 95 } else { 36 }),
        ),
    );

    // 7. Glowing 3D left accent indicator bar on selected card
    if selected {
        let bar_rect = Rect::from_min_max(
            Pos2::new(rect.left() + 4.0, rect.top() + 10.0),
            Pos2::new(rect.left() + 7.5, rect.bottom() - 10.0),
        );
        painter.rect_filled(
            bar_rect.expand(2.5),
            4.0,
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 65),
        );
        painter.rect_filled(bar_rect, 2.5, accent);
    }

    // 8. Layout inner content inside the lifted card rect
    let content_rect = rect.shrink2(Vec2::new(14.0, 8.0));
    let mut child_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(content_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let inner = add_contents(&mut child_ui);

    (response, inner)
}

/// Paints an application icon inside a sculpted 3D glass socket/pedestal.
pub fn paint_icon(ui: &mut Ui, tex: Option<&TextureHandle>, fallback_label: &str, selected: bool) {
    let socket_size = Vec2::splat(44.0);
    let (rect, _) = ui.allocate_exact_size(socket_size, Sense::hover());
    let painter = ui.painter();

    if selected {
        paint_radial_glow(
            painter,
            rect.center(),
            28.0,
            Color32::from_rgba_unmultiplied(ACCENT_CYAN.r(), ACCENT_CYAN.g(), ACCENT_CYAN.b(), 55),
        );
    }

    // Socket 3D shadow + recessed obsidian glass plate
    painter.rect_filled(
        rect.translate(Vec2::new(0.0, 2.0)),
        10.0,
        Color32::from_rgba_unmultiplied(0, 0, 0, 120),
    );
    painter.rect_filled(
        rect,
        10.0,
        if selected {
            Color32::from_rgb(24, 34, 58)
        } else {
            Color32::from_rgb(15, 19, 31)
        },
    );
    painter.rect_stroke(
        rect,
        10.0,
        Stroke::new(
            1.0_f32,
            if selected {
                Color32::from_rgba_unmultiplied(ACCENT_BLUE.r(), ACCENT_BLUE.g(), ACCENT_BLUE.b(), 150)
            } else {
                Color32::from_rgba_unmultiplied(110, 135, 185, 50)
            },
        ),
        egui::StrokeKind::Inside,
    );
    // Top specular glint on socket
    painter.line_segment(
        [
            Pos2::new(rect.left() + 8.0, rect.top() + 1.0),
            Pos2::new(rect.right() - 8.0, rect.top() + 1.0),
        ],
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 55)),
    );

    let icon_rect = rect.shrink(5.0);
    if let Some(tex) = tex {
        painter.image(
            tex.id(),
            icon_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            fallback_label,
            egui::FontId::proportional(12.5),
            Color32::from_rgb(175, 200, 240),
        );
    }
}
