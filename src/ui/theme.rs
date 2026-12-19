use egui::{
    epaint::{Mesh, Vertex},
    Color32, Context, CornerRadius, Pos2, Rect, Shape, Stroke, Vec2, Visuals,
};

pub const BG_DEEP: Color32 = Color32::from_rgb(10, 13, 22);
pub const BG_TOP: Color32 = Color32::from_rgb(16, 22, 38);
pub const ACCENT_CYAN: Color32 = Color32::from_rgb(80, 195, 255);
pub const ACCENT_BLUE: Color32 = Color32::from_rgb(90, 145, 255);
pub const ACCENT_VIOLET: Color32 = Color32::from_rgb(145, 110, 255);
pub const ACCENT_GOLD: Color32 = Color32::from_rgb(255, 205, 85);
pub const ACCENT_RED: Color32 = Color32::from_rgb(245, 95, 105);

pub fn apply_swivl_theme(ctx: &Context) {
    let mut visuals = Visuals::dark();
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.window_fill = Color32::from_rgb(17, 21, 33);
    visuals.window_stroke = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(120, 165, 255, 65));
    visuals.window_corner_radius = CornerRadius::same(14);
    visuals.extreme_bg_color = Color32::from_rgb(11, 14, 24);
    visuals.faint_bg_color = Color32::from_rgb(22, 27, 42);

    visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(20, 25, 39);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(215, 225, 245));
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(26, 32, 49);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(24, 30, 46);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(210, 222, 245));
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(38, 48, 74);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(36, 46, 70);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(110, 185, 255, 160));
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

    visuals.widgets.active.bg_fill = Color32::from_rgb(48, 66, 104);
    visuals.widgets.active.bg_stroke = Stroke::new(1.2_f32, ACCENT_CYAN);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);

    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(70, 140, 255, 95);
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT_CYAN);

    ctx.set_visuals(visuals);
}

/// Paints a vertical gradient quad using a custom vertex-colored mesh.
pub fn paint_vertical_gradient(painter: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = Mesh::default();
    mesh.vertices = vec![
        Vertex {
            pos: rect.left_top(),
            uv: Pos2::ZERO,
            color: top,
        },
        Vertex {
            pos: rect.right_top(),
            uv: Pos2::ZERO,
            color: top,
        },
        Vertex {
            pos: rect.right_bottom(),
            uv: Pos2::ZERO,
            color: bottom,
        },
        Vertex {
            pos: rect.left_bottom(),
            uv: Pos2::ZERO,
            color: bottom,
        },
    ];
    mesh.indices = vec![0, 1, 2, 0, 2, 3];
    painter.add(Shape::mesh(mesh));
}

/// Paints the deep 3D ambient obsidian stage with subtle perspective grid & volumetric light glow.
pub fn paint_ambient_3d_backdrop(painter: &egui::Painter, rect: Rect, time: f64) {
    // Base vertical studio gradient
    paint_vertical_gradient(painter, rect, BG_TOP, BG_DEEP);

    // Soft drifting volumetric glow orbs
    let t = time as f32;
    let orb1 = Pos2::new(
        rect.left() + rect.width() * (0.22 + 0.05 * (t * 0.35).sin()),
        rect.top() + rect.height() * (0.12 + 0.04 * (t * 0.27).cos()),
    );
    let orb2 = Pos2::new(
        rect.left() + rect.width() * (0.80 + 0.05 * (t * 0.31).cos()),
        rect.top() + rect.height() * (0.20 + 0.05 * (t * 0.23).sin()),
    );
    paint_radial_glow(painter, orb1, rect.width() * 0.34, Color32::from_rgba_unmultiplied(55, 130, 255, 22));
    paint_radial_glow(painter, orb2, rect.width() * 0.30, Color32::from_rgba_unmultiplied(135, 85, 255, 18));

    // Subtle 3D perspective floor grid at bottom of viewport
    let horizon_y = rect.top() + rect.height() * 0.62;
    let floor_h = (rect.bottom() - horizon_y).max(1.0);
    let vp = Pos2::new(rect.center().x, horizon_y - rect.height() * 0.25);

    // Perspective depth rays
    let ray_count = 14;
    for i in 0..=ray_count {
        let frac = (i as f32 / ray_count as f32) * 2.0 - 1.0; // -1..1
        let bottom_x = rect.center().x + frac * rect.width() * 0.95;
        let p_bot = Pos2::new(bottom_x, rect.bottom());
        let dir = p_bot - vp;
        let t_hit = (horizon_y - vp.y) / dir.y.max(1.0);
        let p_top = vp + dir * t_hit;
        painter.line_segment(
            [p_top, p_bot],
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(85, 140, 235, 14)),
        );
    }

    // Perspective horizontal scanlines (quadratic spacing for true depth)
    for row in 1..=8 {
        let f = row as f32 / 8.0;
        let y = horizon_y + f * f * floor_h;
        let alpha = (f * 20.0) as u8;
        painter.line_segment(
            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(90, 155, 255, alpha)),
        );
    }

    // Subtle top studio specular line across the window
    painter.line_segment(
        [
            Pos2::new(rect.left() + 24.0, rect.top() + 1.0),
            Pos2::new(rect.right() - 24.0, rect.top() + 1.0),
        ],
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(150, 210, 255, 45)),
    );
}

/// Approximates a soft radial glow with concentric translucent discs.
pub fn paint_radial_glow(painter: &egui::Painter, center: Pos2, radius: f32, color: Color32) {
    let steps = 6;
    for i in (1..=steps).rev() {
        let frac = i as f32 / steps as f32;
        let r = radius * frac;
        let a = ((color.a() as f32) * (1.0 - frac * 0.72) * 0.55) as u8;
        let c = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a);
        painter.circle_filled(center, r, c);
    }
}

/// Paints a 3D beveled button/pill background with shadow, bottom extrusion, and top specular highlight.
pub fn paint_3d_pill(
    painter: &egui::Painter,
    rect: Rect,
    base_color: Color32,
    border_color: Color32,
    elevated: bool,
    rounding: f32,
) {
    // Cast shadow
    let shadow_offset = if elevated { Vec2::new(0.0, 4.0) } else { Vec2::new(0.0, 2.0) };
    painter.rect_filled(
        rect.translate(shadow_offset).expand(if elevated { 1.5 } else { 0.5 }),
        rounding + 1.0,
        Color32::from_rgba_unmultiplied(0, 0, 0, if elevated { 115 } else { 70 }),
    );

    // 3D bottom extrusion lip
    let lip_h = if elevated { 3.0 } else { 2.0 };
    let lip_color = darken(base_color, 0.58);
    painter.rect_filled(rect.translate(Vec2::new(0.0, lip_h)), rounding, lip_color);

    // Main sculpted face
    painter.rect_filled(rect, rounding, base_color);

    // Top-half glass sheen
    let sheen_rect = Rect::from_min_max(
        rect.min + Vec2::new(1.5, 1.0),
        Pos2::new(rect.max.x - 1.5, rect.min.y + rect.height() * 0.48),
    );
    painter.rect_filled(
        sheen_rect,
        (rounding - 1.0).max(2.0),
        Color32::from_rgba_unmultiplied(255, 255, 255, if elevated { 22 } else { 11 }),
    );

    // Crisp rim stroke
    painter.rect_stroke(
        rect,
        rounding,
        Stroke::new(if elevated { 1.3_f32 } else { 1.0_f32 }, border_color),
        egui::StrokeKind::Inside,
    );

    // Top specular highlight edge
    painter.line_segment(
        [
            Pos2::new(rect.left() + rounding, rect.top() + 1.0),
            Pos2::new(rect.right() - rounding, rect.top() + 1.0),
        ],
        Stroke::new(
            1.0_f32,
            Color32::from_rgba_unmultiplied(255, 255, 255, if elevated { 85 } else { 35 }),
        ),
    );
}

pub fn darken(c: Color32, factor: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        (c.r() as f32 * factor) as u8,
        (c.g() as f32 * factor) as u8,
        (c.b() as f32 * factor) as u8,
        c.a(),
    )
}
