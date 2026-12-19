//! Swivl's visual language: smoked-glass slabs with real thickness, lit by
//! the colour of whatever is in focus, laid out on a gently curved stage.
use egui::{
    epaint::{Mesh, PathStroke},
    Color32, Context, CornerRadius, FontFamily, FontId, Pos2, Rect, Shape, Stroke, Ui, Vec2,
    Visuals,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub const BG_DEEP: Color32 = Color32::from_rgb(5, 7, 13);
pub const BG_TOP: Color32 = Color32::from_rgb(14, 18, 31);
pub const INK: Color32 = Color32::from_rgb(238, 243, 252);
pub const INK_DIM: Color32 = Color32::from_rgb(158, 171, 198);
pub const INK_FAINT: Color32 = Color32::from_rgb(104, 117, 146);
pub const ACCENT_CYAN: Color32 = Color32::from_rgb(80, 195, 255);
pub const ACCENT_BLUE: Color32 = Color32::from_rgb(90, 145, 255);
pub const ACCENT_VIOLET: Color32 = Color32::from_rgb(150, 118, 255);
pub const ACCENT_GOLD: Color32 = Color32::from_rgb(255, 205, 85);
pub const ACCENT_RED: Color32 = Color32::from_rgb(248, 96, 108);
pub const ACCENT_GREEN: Color32 = Color32::from_rgb(104, 232, 168);
/// Tint used for anything that has no colour of its own.
pub const NEUTRAL_TINT: Color32 = Color32::from_rgb(112, 152, 222);

static SEMIBOLD: AtomicBool = AtomicBool::new(false);

pub fn font(size: f32) -> FontId {
    FontId::proportional(size)
}

/// Semibold face when Segoe UI is installed, regular otherwise.
pub fn font_bold(size: f32) -> FontId {
    if SEMIBOLD.load(Ordering::Relaxed) {
        FontId::new(size, FontFamily::Name("semibold".into()))
    } else {
        FontId::proportional(size)
    }
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0., 1.))
}

pub fn fade(c: Color32, a: f32) -> Color32 {
    c.gamma_multiply(a.clamp(0., 1.))
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn install_fonts(ctx: &Context) {
    let dir = std::path::PathBuf::from(std::env::var("WINDIR").unwrap_or("C:\\Windows".into()))
        .join("Fonts");
    let mut fonts = egui::FontDefinitions::default();
    let mut chain = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    if let Ok(bytes) = std::fs::read(dir.join("segoeui.ttf")) {
        fonts.font_data.insert(
            "segoe".into(),
            Arc::new(egui::FontData::from_owned(bytes)),
        );
        chain.insert(0, "segoe".into());
        fonts
            .families
            .insert(FontFamily::Proportional, chain.clone());
    }
    if let Ok(bytes) = std::fs::read(dir.join("seguisb.ttf")) {
        fonts.font_data.insert(
            "segoe-sb".into(),
            Arc::new(egui::FontData::from_owned(bytes)),
        );
        chain.insert(0, "segoe-sb".into());
        fonts
            .families
            .insert(FontFamily::Name("semibold".into()), chain);
        SEMIBOLD.store(true, Ordering::Relaxed);
    }
    ctx.set_fonts(fonts);
}

pub fn apply_swivl_theme(ctx: &Context) {
    install_fonts(ctx);
    let mut visuals = Visuals::dark();
    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.window_fill = Color32::from_rgb(15, 19, 31);
    visuals.window_stroke = Stroke::new(1.0_f32, Color32::from_white_alpha(28));
    visuals.window_corner_radius = CornerRadius::same(14);
    visuals.extreme_bg_color = Color32::from_rgb(7, 10, 18);
    visuals.faint_bg_color = Color32::from_rgb(20, 25, 40);
    visuals.override_text_color = None;

    visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(18, 23, 37);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, Color32::from_white_alpha(22));
    visuals.widgets.noninteractive.fg_stroke =
        Stroke::new(1.0_f32, Color32::from_rgb(214, 224, 244));
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(26, 32, 49);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(24, 30, 46);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, INK);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(38, 48, 74);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(36, 46, 70);
    visuals.widgets.hovered.bg_stroke =
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(110, 185, 255, 160));
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

    visuals.widgets.active.bg_fill = Color32::from_rgb(48, 66, 104);
    visuals.widgets.active.bg_stroke = Stroke::new(1.2_f32, ACCENT_CYAN);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);

    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(70, 140, 255, 95);
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT_CYAN);

    visuals.popup_shadow = egui::epaint::Shadow {
        offset: [0, 10],
        blur: 28,
        spread: 0,
        color: Color32::from_black_alpha(190),
    };
    ctx.set_visuals(visuals);
    ctx.style_mut(|style| style.interaction.tooltip_delay = 0.28);
}

/// Frame shared by every modal: a thick pane of dark glass floating far
/// above the stage.
pub fn panel_frame(accent: Color32) -> egui::Frame {
    egui::Frame::new()
        .fill(Color32::from_rgb(13, 17, 28))
        .stroke(Stroke::new(1.0_f32, mix(Color32::from_white_alpha(46), accent, 0.45)))
        .corner_radius(CornerRadius::same(18))
        .shadow(egui::epaint::Shadow {
            offset: [0, 22],
            blur: 56,
            spread: 4,
            color: Color32::from_black_alpha(215),
        })
}

/// Lay out one line of text, eliding with an ellipsis at `max_width`.
pub fn line(
    ui: &Ui,
    text: &str,
    font: FontId,
    color: Color32,
    max_width: f32,
) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping {
        max_width: max_width.max(8.),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    ui.fonts(|f| f.layout_job(job))
}

pub fn paint_vertical_gradient(painter: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.indices = vec![0, 1, 2, 0, 2, 3];
    painter.add(Shape::mesh(mesh));
}

pub fn paint_radial_glow(p: &egui::Painter, center: Pos2, radius: f32, color: Color32) {
    paint_ellipse_glow(p, center, Vec2::splat(radius), color);
}

pub fn paint_ellipse_glow(p: &egui::Painter, center: Pos2, radii: Vec2, color: Color32) {
    let mut m = Mesh::default();
    m.colored_vertex(center, color);
    // A mid ring keeps the falloff soft instead of a linear cone.
    for (k, c) in [(0.5, fade(color, 0.42)), (1., Color32::TRANSPARENT)] {
        for i in 0..=40 {
            let a = i as f32 * std::f32::consts::TAU / 40.;
            m.colored_vertex(center + Vec2::angled(a) * radii * k, c);
        }
    }
    for i in 0..40u32 {
        m.add_triangle(0, 1 + i, 2 + i);
        let (a, b) = (1 + i, 42 + i);
        m.add_triangle(a, b, b + 1);
        m.add_triangle(a, b + 1, a + 1);
    }
    p.add(Shape::mesh(m));
}

/// The stage is a shallow cylinder: things further from the focus line sit
/// deeper, so they narrow toward a vanishing point.
#[derive(Clone, Copy)]
pub struct Warp {
    pub cx: f32,
    pub focus_y: f32,
    pub span: f32,
    pub k: f32,
}

impl Warp {
    pub const NONE: Self = Self {
        cx: 0.,
        focus_y: 0.,
        span: 1.,
        k: 0.,
    };
    /// 0 at the focus line, 1 at the far edge of the stage.
    pub fn depth(&self, y: f32) -> f32 {
        ((y - self.focus_y) / self.span).abs().min(1.)
    }
    pub fn x(&self, x: f32, y: f32) -> f32 {
        let d = self.depth(y);
        self.cx + (x - self.cx) * (1. - self.k * d * d)
    }
}

/// A slab of glass: bevelled face, visible thickness, soft cast shadow.
pub struct Slab {
    pub rect: Rect,
    pub radius: f32,
    pub warp: Warp,
    pub top: Color32,
    pub bottom: Color32,
    /// Coloured light pooled inside the glass: centre, reach, colour.
    pub wash: Option<(Pos2, f32, Color32)>,
    pub rim_top: Color32,
    pub rim_bottom: Color32,
    /// Height of the visible lower edge.
    pub thickness: f32,
    pub edge: Color32,
    /// Shadow blur, drop and opacity.
    pub shadow: (f32, f32, f32),
    pub glow: Option<Color32>,
}

impl Slab {
    pub fn new(rect: Rect, radius: f32, base: Color32) -> Self {
        Self {
            rect,
            radius,
            warp: Warp::NONE,
            top: mix(base, Color32::WHITE, 0.07),
            bottom: mix(base, Color32::BLACK, 0.3),
            wash: None,
            rim_top: Color32::from_white_alpha(44),
            rim_bottom: Color32::from_white_alpha(10),
            thickness: 2.,
            edge: mix(base, Color32::BLACK, 0.62),
            shadow: (10., 3., 0.4),
            glow: None,
        }
    }
}

/// Left and right boundary of a rounded rect at a handful of heights.
fn slab_rows(rect: Rect, radius: f32) -> Vec<(f32, f32)> {
    const N: usize = 5;
    let r = radius.min(rect.height() * 0.5).min(rect.width() * 0.5);
    let mut rows = Vec::with_capacity(2 * N + 2);
    for i in (0..=N).rev() {
        let a = i as f32 / N as f32 * std::f32::consts::FRAC_PI_2;
        rows.push((rect.top() + r * (1. - a.sin()), r * (1. - a.cos())));
    }
    // Interior bands let the face curve with the stage and carry a sheen.
    let (y0, y1) = (rect.top() + r, rect.bottom() - r);
    for i in 1..4 {
        rows.push((lerp(y0, y1, i as f32 / 4.), 0.));
    }
    for i in 0..=N {
        let a = i as f32 / N as f32 * std::f32::consts::FRAC_PI_2;
        rows.push((rect.bottom() - r * (1. - a.sin()), r * (1. - a.cos())));
    }
    rows
}

fn slab_outline(rect: Rect, radius: f32, warp: &Warp) -> Vec<Pos2> {
    let rows = slab_rows(rect, radius);
    let mut pts = Vec::with_capacity(rows.len() * 2);
    for &(y, inset) in &rows {
        pts.push(Pos2::new(warp.x(rect.left() + inset, y), y));
    }
    for &(y, inset) in rows.iter().rev() {
        pts.push(Pos2::new(warp.x(rect.right() - inset, y), y));
    }
    pts.dedup_by(|a, b| a.distance_sq(*b) < 0.01);
    pts
}

pub fn paint_slab(p: &egui::Painter, s: &Slab) {
    let warp = &s.warp;
    let cy = s.rect.center().y;
    let bounds = Rect::from_x_y_ranges(
        warp.x(s.rect.left(), cy)..=warp.x(s.rect.right(), cy),
        s.rect.y_range(),
    );
    if let Some(glow) = s.glow {
        p.add(
            egui::epaint::Shadow {
                offset: [0, 0],
                blur: 30,
                spread: 1,
                color: glow,
            }
            .as_shape(bounds, s.radius),
        );
    }
    let (blur, drop, opacity) = s.shadow;
    if opacity > 0. {
        p.add(
            egui::epaint::Shadow {
                offset: [0, drop.round() as i8],
                blur: blur.round() as u8,
                spread: 0,
                color: Color32::from_black_alpha((opacity * 255.) as u8),
            }
            .as_shape(bounds, s.radius),
        );
    }
    let outline = slab_outline(s.rect, s.radius, warp);
    if s.thickness > 0.2 {
        let lower: Vec<Pos2> = outline
            .iter()
            .map(|q| *q + Vec2::new(0., s.thickness))
            .collect();
        p.add(Shape::convex_polygon(lower, s.edge, Stroke::NONE));
    }
    // An anti-aliased silhouette, then the shaded face just inside it.
    p.add(Shape::convex_polygon(
        outline.clone(),
        mix(s.top, s.bottom, 0.5),
        Stroke::NONE,
    ));
    const COLS: usize = 12;
    let inner = s.rect.shrink(0.6);
    let rows = slab_rows(inner, (s.radius - 0.6).max(0.));
    let mut mesh = Mesh::default();
    for &(y, inset) in &rows {
        let v = (y - inner.top()) / inner.height().max(1.);
        // Glass catches most of its light along the upper bevel.
        let base = mix(s.top, s.bottom, v.powf(0.8));
        // The upper half of the pane reflects the room.
        let sheen = (1. - v / 0.55).clamp(0., 1.);
        let base = mix(base, Color32::WHITE, 0.055 * sheen * sheen * (s.top.a() as f32 / 255.));
        for j in 0..=COLS {
            let u = j as f32 / COLS as f32;
            let x = lerp(inner.left() + inset, inner.right() - inset, u);
            let pos = Pos2::new(warp.x(x, y), y);
            let color = match s.wash {
                Some((c, reach, tint)) => {
                    let d = (1. - pos.distance(c) / reach).max(0.);
                    mix(base, tint, d * d * (tint.a() as f32 / 255.))
                }
                None => base,
            };
            mesh.colored_vertex(pos, color);
        }
    }
    let w = COLS as u32 + 1;
    for r in 0..rows.len() as u32 - 1 {
        for j in 0..COLS as u32 {
            let k = r * w + j;
            mesh.add_triangle(k, k + 1, k + w);
            mesh.add_triangle(k + 1, k + w + 1, k + w);
        }
    }
    p.add(Shape::mesh(mesh));
    let (rt, rb) = (s.rim_top, s.rim_bottom);
    p.add(Shape::closed_line(
        outline,
        PathStroke::new_uv(1.0_f32, move |r: Rect, q: Pos2| {
            let t = ((q.y - r.top()) / r.height().max(1.)).clamp(0., 1.);
            mix(rt, rb, t.powf(0.6))
        }),
    ));
}

/// A keyboard key: small, chunky, unmistakably pressable. Returns its width.
pub fn paint_keycap(ui: &Ui, left_center: Pos2, text: &str, opacity: f32) -> f32 {
    let galley = line(ui, text, font_bold(11.), fade(INK, opacity), 200.);
    let w = (galley.size().x + 12.).max(22.);
    let rect = Rect::from_min_size(left_center - Vec2::new(0., 10.), Vec2::new(w, 19.));
    let mut slab = Slab::new(rect, 5., fade(Color32::from_rgb(44, 53, 78), opacity));
    slab.rim_top = Color32::from_white_alpha((70. * opacity) as u8);
    slab.edge = fade(Color32::from_rgb(8, 11, 20), opacity);
    slab.thickness = 2.5;
    slab.shadow = (4., 1., 0.3 * opacity);
    paint_slab(ui.painter(), &slab);
    ui.painter().galley(
        rect.center() - galley.size() * 0.5 - Vec2::new(0., 0.5),
        galley,
        INK,
    );
    w
}

/// Tiny tinted label. Returns its width.
pub fn paint_chip(ui: &Ui, left_center: Pos2, text: &str, color: Color32, opacity: f32) -> f32 {
    let fg = fade(mix(color, Color32::WHITE, 0.35), opacity);
    let galley = line(ui, text, font_bold(9.5), fg, 160.);
    let w = galley.size().x + 12.;
    let rect = Rect::from_min_size(left_center - Vec2::new(0., 8.), Vec2::new(w, 16.));
    let p = ui.painter();
    p.rect_filled(rect, 8., fade(color, 0.16 * opacity));
    p.rect_stroke(
        rect,
        8.,
        Stroke::new(1.0_f32, fade(color, 0.42 * opacity)),
        egui::StrokeKind::Inside,
    );
    p.galley(rect.center() - galley.size() * 0.5, galley, fg);
    w
}

fn hash01(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.
}

/// The stage: deep space lit by the focused item's colour, with slow dust
/// drifting at different depths.
pub fn paint_backdrop(p: &egui::Painter, rect: Rect, time: f64, ambient: Color32) {
    paint_vertical_gradient(p, rect, BG_TOP, BG_DEEP);
    let w = rect.width();
    paint_ellipse_glow(
        p,
        rect.left_top() + Vec2::new(w * 0.16, -30.),
        Vec2::new(w * 0.85, rect.height() * 0.75),
        fade(ambient, 0.42),
    );
    paint_ellipse_glow(
        p,
        rect.right_bottom() + Vec2::new(-w * 0.1, 60.),
        Vec2::new(w * 0.7, rect.height() * 0.6),
        fade(mix(ambient, ACCENT_VIOLET, 0.6), 0.24),
    );
    let t = time as f32;
    for i in 0..34u32 {
        let depth = hash01(i * 3 + 1);
        let size = 0.8 + depth * 1.9;
        let x = rect.left()
            + (hash01(i * 3 + 2) * w + (t * (0.25 + depth * 0.5) + i as f32).sin() * 14.)
                .rem_euclid(w);
        let travel = rect.height() + 40.;
        let y = rect.bottom() + 20.
            - (hash01(i * 3 + 3) * travel + t * (3. + depth * 9.)).rem_euclid(travel);
        let twinkle = 0.55 + 0.45 * (t * (0.4 + depth) + i as f32 * 1.7).sin();
        let color = fade(mix(ambient, Color32::WHITE, 0.55), (0.09 + depth * 0.22) * twinkle);
        paint_radial_glow(p, Pos2::new(x, y), size * 3.2, color);
        p.circle_filled(Pos2::new(x, y), size * 0.5, color);
    }
    let floor = Rect::from_min_max(
        Pos2::new(rect.left(), rect.bottom() - 120.),
        rect.right_bottom(),
    );
    paint_vertical_gradient(p, floor, Color32::TRANSPARENT, Color32::from_black_alpha(120));
    p.rect_stroke(
        rect,
        8.,
        Stroke::new(1.0_f32, Color32::from_white_alpha(22)),
        egui::StrokeKind::Inside,
    );
}
