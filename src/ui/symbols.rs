use crate::ui::theme::*;
use egui::{Color32, Painter, Pos2, Stroke, Vec2};
use std::f32::consts::{PI, TAU};

/// Hand-drawn vector magnifying glass icon.
pub fn paint_search_icon(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let r = size * 0.30;
    let lens_c = center + Vec2::new(-size * 0.08, -size * 0.08);
    let stroke = Stroke::new((size * 0.11).max(1.5), color);
    painter.circle_stroke(lens_c, r, stroke);
    let handle_start = lens_c + Vec2::splat(r * 0.72);
    let handle_end = center + Vec2::splat(size * 0.38);
    painter.line_segment(
        [handle_start, handle_end],
        Stroke::new((size * 0.13).max(1.8), color),
    );
}

/// Hand-drawn classic Power icon (open circle arc + vertical stem).
pub fn paint_power_icon(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let r = size * 0.36;
    let stroke = Stroke::new((size * 0.12).max(1.6), color);
    let segs = 22;
    let start_a = -PI * 0.25; // top-right gap
    let end_a = PI * 1.25; // wrap around bottom to top-left
    let mut prev = None;
    for i in 0..=segs {
        let t = i as f32 / segs as f32;
        let a = start_a + t * (end_a - start_a);
        let p = Pos2::new(center.x + a.cos() * r, center.y + a.sin() * r);
        if let Some(p0) = prev {
            painter.line_segment([p0, p], stroke);
        }
        prev = Some(p);
    }
    // Top vertical stem
    painter.line_segment(
        [
            Pos2::new(center.x, center.y - r * 1.15),
            Pos2::new(center.x, center.y - r * 0.05),
        ],
        stroke,
    );
}

/// Hand-drawn Restart circular arrow icon.
pub fn paint_restart_icon(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let r = size * 0.36;
    let stroke = Stroke::new((size * 0.12).max(1.6), color);
    let segs = 20;
    let start_a = -PI * 0.75;
    let end_a = PI * 0.85;
    let mut prev = None;
    let mut last_pt = center;
    for i in 0..=segs {
        let t = i as f32 / segs as f32;
        let a = start_a + t * (end_a - start_a);
        let p = Pos2::new(center.x + a.cos() * r, center.y + a.sin() * r);
        if let Some(p0) = prev {
            painter.line_segment([p0, p], stroke);
        }
        prev = Some(p);
        last_pt = p;
    }
    // Arrowhead at start_a (top-left)
    let tip = Pos2::new(center.x + start_a.cos() * r, center.y + start_a.sin() * r);
    let _ = last_pt;
    let arm = size * 0.20;
    painter.line_segment([tip, tip + Vec2::new(arm, -arm * 0.15)], stroke);
    painter.line_segment([tip, tip + Vec2::new(arm * 0.15, arm)], stroke);
}

/// Hand-drawn Sign-out doorway + exit arrow icon.
pub fn paint_signout_icon(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let s = size * 0.36;
    let stroke = Stroke::new((size * 0.11).max(1.5), color);
    // Left doorway bracket
    let tl = Pos2::new(center.x - s, center.y - s);
    let bl = Pos2::new(center.x - s, center.y + s);
    let tr = Pos2::new(center.x - s * 0.15, center.y - s);
    let br = Pos2::new(center.x - s * 0.15, center.y + s);
    painter.line_segment([tr, tl], stroke);
    painter.line_segment([tl, bl], stroke);
    painter.line_segment([bl, br], stroke);

    // Arrow pointing right
    let mid_l = Pos2::new(center.x - s * 0.35, center.y);
    let tip = Pos2::new(center.x + s, center.y);
    painter.line_segment([mid_l, tip], stroke);
    painter.line_segment([tip, tip + Vec2::new(-s * 0.45, -s * 0.45)], stroke);
    painter.line_segment([tip, tip + Vec2::new(-s * 0.45, s * 0.45)], stroke);
}

/// Hand-drawn crisp X icon.
pub fn paint_close_icon(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let s = size * 0.30;
    let stroke = Stroke::new((size * 0.13).max(1.5), color);
    painter.line_segment(
        [center + Vec2::new(-s, -s), center + Vec2::new(s, s)],
        stroke,
    );
    painter.line_segment(
        [center + Vec2::new(s, -s), center + Vec2::new(-s, s)],
        stroke,
    );
}

/// Real-time 3D perspective-projected dual-ring gyroscopic spinner.
pub fn paint_3d_spinner(painter: &Painter, center: Pos2, radius: f32, time: f64) {
    let t = time as f32 * 0.56;
    paint_radial_glow(
        painter,
        center,
        radius * 1.45,
        Color32::from_rgba_unmultiplied(
            accent_cyan().r(),
            accent_cyan().g(),
            accent_cyan().b(),
            55,
        ),
    );

    draw_spinner_ring(painter, center, radius, t * 2.1, t * 1.3, accent_cyan());
    draw_spinner_ring(
        painter,
        center,
        radius * 0.74,
        -t * 1.7,
        t * 2.4,
        accent_violet(),
    );

    // Glowing central core orb
    let pulse = 0.85 + 0.15 * (t * 4.0).sin();
    painter.circle_filled(center, (radius * 0.18 * pulse).max(2.0), accent_cyan());
    painter.circle_filled(
        center - Vec2::splat(radius * 0.04),
        (radius * 0.08 * pulse).max(1.0),
        Color32::WHITE,
    );
}

fn draw_spinner_ring(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    rx: f32,
    ry: f32,
    color: Color32,
) {
    let segs = 32;
    let (sx, cx) = rx.sin_cos();
    let (sy, cy) = ry.sin_cos();
    let fov = radius * 4.5;

    for i in 0..segs {
        let a0 = (i as f32 / segs as f32) * TAU;
        let a1 = ((i + 1) as f32 / segs as f32) * TAU;

        let p0 = rot_xy(
            [
                a0.cos() * radius,
                a0.sin() * radius * 0.4,
                a0.sin() * radius * 0.9,
            ],
            sx,
            cx,
            sy,
            cy,
        );
        let p1 = rot_xy(
            [
                a1.cos() * radius,
                a1.sin() * radius * 0.4,
                a1.sin() * radius * 0.9,
            ],
            sx,
            cx,
            sy,
            cy,
        );

        let z_mid = (p0[2] + p1[2]) * 0.5;
        let depth = ((z_mid + radius) / (2.0 * radius)).clamp(0.0, 1.0);
        let s0 = proj(p0, center, fov);
        let s1 = proj(p1, center, fov);
        let width = radius * (0.085 + 0.13 * depth);
        let face = color.lerp_to_gamma(Color32::WHITE, depth.powi(4) * 0.48);
        painter.line_segment(
            [s0, s1],
            Stroke::new(width, face.gamma_multiply(0.35 + depth * 0.65)),
        );
        let light = Vec2::splat(-width * 0.14);
        painter.line_segment(
            [s0 + light, s1 + light],
            Stroke::new(
                width * 0.32,
                Color32::from_white_alpha((155. * depth) as u8),
            ),
        );
    }
}

fn rot_xy(v: [f32; 3], sx: f32, cx: f32, sy: f32, cy: f32) -> [f32; 3] {
    let y1 = v[1] * cx - v[2] * sx;
    let z1 = v[1] * sx + v[2] * cx;
    let x2 = v[0] * cy + z1 * sy;
    let z2 = -v[0] * sy + z1 * cy;
    [x2, y1, z2]
}

fn proj(v: [f32; 3], center: Pos2, fov: f32) -> Pos2 {
    let persp = fov / (fov - v[2]).max(20.0);
    Pos2::new(center.x + v[0] * persp, center.y + v[1] * persp)
}
