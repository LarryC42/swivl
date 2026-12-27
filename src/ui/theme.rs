//! Swivl's visual language: smoked-glass slabs with real thickness, lit by
//! the colour of whatever is in focus, laid out on a gently curved stage.
use crate::model::Scheme;
use egui::{
    epaint::{Mesh, PathStroke},
    Color32, Context, CornerRadius, FontFamily, FontId, Pos2, Rect, Shape, Stroke, Ui, Vec2,
    Visuals,
};
use std::hash::{Hash, Hasher};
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

/// The colour scheme in use, as its place in [`Scheme::ALL`].
static SCHEME: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Choose the colours everything is painted in from here on. True when
/// that is a change.
pub fn set_scheme(scheme: Scheme) -> bool {
    let at = Scheme::ALL.iter().position(|s| *s == scheme).unwrap_or(0) as u8;
    SCHEME.swap(at, Ordering::Relaxed) != at
}

pub fn scheme() -> Scheme {
    Scheme::ALL[SCHEME.load(Ordering::Relaxed) as usize % Scheme::ALL.len()]
}

/// `colour` as `scheme` has it. The interface is drawn in the blues of the
/// first scheme; the others turn those blues to their own hue and leave
/// every other colour (gold pins, red warnings, wood, rope) as it is.
pub fn recolor(scheme: Scheme, colour: Color32) -> Color32 {
    if scheme == Scheme::Ocean {
        return colour;
    }
    let [r, g, b, _] = colour.to_array().map(f32::from);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let range = max - min;
    if range < 1. {
        return colour;
    }
    let hue = 60.
        * if max == r {
            ((g - b) / range).rem_euclid(6.)
        } else if max == g {
            (b - r) / range + 2.
        } else {
            (r - g) / range + 4.
        };
    if !(170. ..=290.).contains(&hue) {
        return colour;
    }
    let (target, spread, vivid) = scheme.tone();
    let hue = (target + (hue - 201.) * spread).rem_euclid(360.) / 60.;
    let chroma = range * vivid.min(max / range);
    let x = chroma * (1. - (hue % 2. - 1.).abs());
    let (r2, g2, b2) = match hue as u32 {
        0 => (chroma, x, 0.),
        1 => (x, chroma, 0.),
        2 => (0., chroma, x),
        3 => (0., x, chroma),
        4 => (x, 0., chroma),
        _ => (chroma, 0., x),
    };
    let floor = max - chroma;
    let (r2, g2, b2) = (r2 + floor, g2 + floor, b2 + floor);
    // Yellows and greens look brighter than blues of the same strength:
    // dark surfaces are held to how dark they were, bright accents less so.
    let luma = |r: f32, g: f32, b: f32| 0.299 * r + 0.587 * g + 0.114 * b;
    let keep = (luma(r, g, b) / luma(r2, g2, b2).max(1.))
        .powf(lerp(0.75, 0.2, max / 255.))
        .clamp(0.6, 1.3);
    let level = |v: f32| (v * keep).round().clamp(0., 255.) as u8;
    Color32::from_rgb(level(r2), level(g2), level(b2))
}

/// The colour a card glows in. In the first scheme that is its icon's own
/// colour; the others keep only a trace of it under their accent.
pub fn scheme_tint(own: Color32) -> Color32 {
    if scheme() == Scheme::Ocean {
        own
    } else {
        mix(accent_cyan(), own, 0.2)
    }
}

/// An opaque colour of the interface, in the scheme in use.
pub fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    recolor(scheme(), Color32::from_rgb(r, g, b))
}

pub fn accent_cyan() -> Color32 {
    recolor(scheme(), ACCENT_CYAN)
}
pub fn accent_blue() -> Color32 {
    recolor(scheme(), ACCENT_BLUE)
}
pub fn accent_violet() -> Color32 {
    recolor(scheme(), ACCENT_VIOLET)
}
pub fn neutral_tint() -> Color32 {
    recolor(scheme(), NEUTRAL_TINT)
}
pub fn bg_deep() -> Color32 {
    recolor(scheme(), BG_DEEP)
}
pub fn bg_top() -> Color32 {
    recolor(scheme(), BG_TOP)
}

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
        fonts
            .font_data
            .insert("segoe".into(), Arc::new(egui::FontData::from_owned(bytes)));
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
    visuals.window_fill = rgb(15, 19, 31);
    visuals.window_stroke = Stroke::new(1.0_f32, Color32::from_white_alpha(28));
    visuals.window_corner_radius = CornerRadius::same(14);
    visuals.extreme_bg_color = rgb(7, 10, 18);
    visuals.faint_bg_color = rgb(20, 25, 40);
    visuals.override_text_color = None;

    visuals.widgets.noninteractive.bg_fill = rgb(18, 23, 37);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, Color32::from_white_alpha(22));
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, rgb(214, 224, 244));
    visuals.widgets.inactive.bg_fill = rgb(26, 32, 49);
    visuals.widgets.inactive.weak_bg_fill = rgb(24, 30, 46);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, INK);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);

    visuals.widgets.hovered.bg_fill = rgb(38, 48, 74);
    visuals.widgets.hovered.weak_bg_fill = rgb(36, 46, 70);
    visuals.widgets.hovered.bg_stroke =
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(110, 185, 255, 160));
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);

    visuals.widgets.active.bg_fill = rgb(48, 66, 104);
    visuals.widgets.active.bg_stroke = Stroke::new(1.2_f32, accent_cyan());
    visuals.widgets.active.corner_radius = CornerRadius::same(8);

    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(70, 140, 255, 95);
    visuals.selection.stroke = Stroke::new(1.0_f32, accent_cyan());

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
        .fill(rgb(13, 17, 28))
        .stroke(Stroke::new(
            1.0_f32,
            mix(Color32::from_white_alpha(46), accent, 0.45),
        ))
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
        let base = mix(
            base,
            Color32::WHITE,
            0.055 * sheen * sheen * (s.top.a() as f32 / 255.),
        );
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

/// A rectangle with its corners cut off.
pub fn octagon(rect: Rect, cut: f32) -> Vec<Pos2> {
    let c = cut.min(rect.height() * 0.5).min(rect.width() * 0.5);
    let (l, r, t, b) = (rect.left(), rect.right(), rect.top(), rect.bottom());
    vec![
        Pos2::new(l + c, t),
        Pos2::new(r - c, t),
        Pos2::new(r, t + c),
        Pos2::new(r, b - c),
        Pos2::new(r - c, b),
        Pos2::new(l + c, b),
        Pos2::new(l, b - c),
        Pos2::new(l, t + c),
    ]
}

/// A hexagon standing on a point, filling `rect`.
pub fn hexagon(rect: Rect) -> Vec<Pos2> {
    let (l, r, t, b) = (rect.left(), rect.right(), rect.top(), rect.bottom());
    let q = rect.height() * 0.25;
    let cx = rect.center().x;
    vec![
        Pos2::new(cx, t),
        Pos2::new(r, t + q),
        Pos2::new(r, b - q),
        Pos2::new(cx, b),
        Pos2::new(l, b - q),
        Pos2::new(l, t + q),
    ]
}

/// A slab of glass cut to any convex outline. Takes its colours from `s`;
/// `s.rect` should bound the outline and `s.radius` rounds its shadow.
pub fn paint_gem(p: &egui::Painter, outline: &[Pos2], s: &Slab) {
    if let Some(glow) = s.glow {
        p.add(
            egui::epaint::Shadow {
                offset: [0, 0],
                blur: 30,
                spread: 1,
                color: glow,
            }
            .as_shape(s.rect, s.radius),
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
            .as_shape(s.rect.shrink(s.rect.width() * 0.04), s.radius),
        );
    }
    if s.thickness > 0.2 {
        let lower = outline
            .iter()
            .map(|q| *q + Vec2::new(0., s.thickness))
            .collect();
        p.add(Shape::convex_polygon(lower, s.edge, Stroke::NONE));
    }
    p.add(Shape::convex_polygon(
        outline.to_vec(),
        mix(s.top, s.bottom, 0.5),
        Stroke::NONE,
    ));
    let c = s.rect.center();
    let shade = |q: Pos2| {
        let v = ((q.y - s.rect.top()) / s.rect.height().max(1.)).clamp(0., 1.);
        let base = mix(s.top, s.bottom, v.powf(0.8));
        let sheen = (1. - v / 0.55).clamp(0., 1.);
        let base = mix(
            base,
            Color32::WHITE,
            0.055 * sheen * sheen * (s.top.a() as f32 / 255.),
        );
        match s.wash {
            Some((at, reach, tint)) => {
                let d = (1. - q.distance(at) / reach).max(0.);
                mix(base, tint, d * d * (tint.a() as f32 / 255.))
            }
            None => base,
        }
    };
    // Rings of vertices from the centre out, so light pools smoothly.
    const RINGS: [f32; 3] = [0.34, 0.68, 0.985];
    let n = outline.len() as u32;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(c, shade(c));
    for k in RINGS {
        for q in outline {
            let at = c + (*q - c) * k;
            mesh.colored_vertex(at, shade(at));
        }
    }
    for i in 0..n {
        let j = (i + 1) % n;
        mesh.add_triangle(0, 1 + i, 1 + j);
        for ring in 0..RINGS.len() as u32 - 1 {
            let (a, b) = (1 + ring * n, 1 + (ring + 1) * n);
            mesh.add_triangle(a + i, b + i, b + j);
            mesh.add_triangle(a + i, b + j, a + j);
        }
    }
    p.add(Shape::mesh(mesh));
    let (rt, rb) = (s.rim_top, s.rim_bottom);
    p.add(Shape::closed_line(
        outline.to_vec(),
        PathStroke::new_uv(1.0_f32, move |r: Rect, q: Pos2| {
            let t = ((q.y - r.top()) / r.height().max(1.)).clamp(0., 1.);
            mix(rt, rb, t.powf(0.6))
        }),
    ));
}

/// A disc shaded from the centre out through `stops` (fraction of the
/// radius, colour).
pub fn paint_disc(p: &egui::Painter, c: Pos2, r: f32, stops: &[(f32, Color32)]) {
    const N: u32 = 56;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(c, stops[0].1);
    for &(k, color) in &stops[1..] {
        for i in 0..N {
            let a = i as f32 * std::f32::consts::TAU / N as f32;
            mesh.colored_vertex(c + Vec2::angled(a) * r * k, color);
        }
    }
    for i in 0..N {
        let j = (i + 1) % N;
        mesh.add_triangle(0, 1 + i, 1 + j);
        for ring in 0..stops.len() as u32 - 2 {
            let (a, b) = (1 + ring * N, 1 + (ring + 1) * N);
            mesh.add_triangle(a + i, b + i, b + j);
            mesh.add_triangle(a + i, b + j, a + j);
        }
    }
    p.add(Shape::mesh(mesh));
}

/// A soap bubble: clear in the middle, bright at the skin, with the room
/// reflected in it. `lit` from 0 to 1 is how much it is in focus.
pub fn paint_orb(p: &egui::Painter, c: Pos2, r: f32, tint: Color32, lit: f32, bright: f32) {
    paint_radial_glow(
        p,
        c + Vec2::new(0., r * 0.14),
        r * 1.28,
        Color32::from_black_alpha((95. * bright) as u8),
    );
    if lit > 0.01 {
        paint_radial_glow(p, c, r * 1.45, fade(tint, 0.3 * lit));
    }
    let sky = rgb(120, 190, 255);
    paint_disc(
        p,
        c,
        r,
        &[
            (
                0.,
                fade(mix(rgb(13, 19, 33), tint, 0.12 + 0.1 * lit), 0.66 * bright),
            ),
            (
                0.62,
                fade(mix(rgb(16, 24, 42), tint, 0.2 + 0.12 * lit), 0.56 * bright),
            ),
            (0.9, fade(mix(tint, sky, 0.5), (0.3 + 0.14 * lit) * bright)),
            (
                1.,
                fade(mix(tint, Color32::WHITE, 0.55), (0.5 + 0.3 * lit) * bright),
            ),
        ],
    );
    p.circle_stroke(
        c,
        r,
        Stroke::new(
            1.2_f32,
            fade(
                mix(Color32::WHITE, tint, 0.35),
                (0.42 + 0.45 * lit) * bright,
            ),
        ),
    );
    // Reflections: a window up and to the left, colour pooling opposite it.
    paint_ellipse_glow(
        p,
        c + Vec2::new(-0.42 * r, -0.5 * r),
        Vec2::new(0.36 * r, 0.21 * r),
        Color32::from_white_alpha((70. * bright) as u8),
    );
    paint_ellipse_glow(
        p,
        c + Vec2::new(0.46 * r, 0.52 * r),
        Vec2::new(0.34 * r, 0.2 * r),
        fade(accent_violet(), 0.26 * bright),
    );
    paint_ellipse_glow(
        p,
        c + Vec2::new(-0.5 * r, 0.46 * r),
        Vec2::new(0.24 * r, 0.15 * r),
        fade(accent_cyan(), 0.16 * bright),
    );
}

/// 0 to 1 with a soft start and stop.
pub fn smoothstep(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

/// 0 to 1, overshooting a little before it settles.
pub fn ease_out_back(x: f32) -> f32 {
    let x = x.clamp(0., 1.) - 1.;
    1. + 2.2 * x * x * x + 1.2 * x * x
}

/// Move everything a `Ui` painted since `start` (a `Shape::Noop` marker added
/// beforehand): how whole cards are scaled and panels slid as one piece.
pub fn transform_since(
    ui: &Ui,
    start: egui::layers::ShapeIdx,
    transform: egui::emath::TSTransform,
) {
    let end = ui.painter().add(Shape::Noop);
    let layer = ui.layer_id();
    ui.ctx()
        .graphics_mut(|g| g.entry(layer).transform_range(start, end, transform));
}

/// Bend everything a `Ui` painted since `start` through `warp`: the shapes
/// are turned into triangles first, so text tilts and curves with the rest.
/// This is how cards stand in perspective on ribbons, rings and tiers.
/// Split every triangle edge longer than `limit`, so that a mesh about to
/// be bent has corners enough to follow the curve. Neighbours share the new
/// corners, so no seams open.
fn refine(mesh: &mut egui::Mesh, limit: f32) {
    let far = limit * limit;
    let long = |mesh: &egui::Mesh, a: u32, b: u32| {
        (mesh.vertices[a as usize].pos - mesh.vertices[b as usize].pos).length_sq() > far
    };
    for _ in 0..4 {
        // Most meshes are text, whose triangles are small already: those
        // are left alone without building anything.
        if !mesh
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .any(|t| long(mesh, t[0], t[1]) || long(mesh, t[1], t[2]) || long(mesh, t[2], t[0]))
        {
            break;
        }
        let mut mids = std::collections::HashMap::<(u32, u32), u32>::new();
        let mut out = Vec::with_capacity(mesh.indices.len());
        let mut split = false;
        for tri in 0..mesh.indices.len() / 3 {
            let v = [
                mesh.indices[tri * 3],
                mesh.indices[tri * 3 + 1],
                mesh.indices[tri * 3 + 2],
            ];
            let mut m = [None; 3];
            for e in 0..3 {
                let (a, b) = (v[e], v[(e + 1) % 3]);
                let (va, vb) = (mesh.vertices[a as usize], mesh.vertices[b as usize]);
                if (va.pos - vb.pos).length_sq() <= far {
                    continue;
                }
                let key = (a.min(b), a.max(b));
                let at = *mids.entry(key).or_insert_with(|| {
                    mesh.vertices.push(egui::epaint::Vertex {
                        pos: va.pos + (vb.pos - va.pos) * 0.5,
                        uv: va.uv + (vb.uv - va.uv) * 0.5,
                        color: mix(va.color, vb.color, 0.5),
                    });
                    mesh.vertices.len() as u32 - 1
                });
                m[e] = Some(at);
            }
            match (m[0], m[1], m[2]) {
                (None, None, None) => out.extend(v),
                (Some(a), Some(b), Some(c)) => {
                    out.extend([v[0], a, c, a, v[1], b, c, b, v[2], a, b, c]);
                }
                _ => {
                    if m.iter().flatten().count() == 1 {
                        let e = m.iter().position(Option::is_some).unwrap_or(0);
                        let mid = m[e].unwrap_or(v[e]);
                        let (a, b, c) = (v[e], v[(e + 1) % 3], v[(e + 2) % 3]);
                        out.extend([a, mid, c, mid, b, c]);
                    } else {
                        let e = m.iter().position(Option::is_none).unwrap_or(0);
                        let (a, b, c) = (v[e], v[(e + 1) % 3], v[(e + 2) % 3]);
                        let (bc, ca) = (m[(e + 1) % 3].unwrap_or(b), m[(e + 2) % 3].unwrap_or(c));
                        out.extend([c, ca, bc, a, b, bc, a, bc, ca]);
                    }
                }
            }
            split |= m.iter().any(Option::is_some);
        }
        mesh.indices = out;
        if !split {
            break;
        }
    }
}

pub fn warp_since(
    ui: &Ui,
    start: egui::layers::ShapeIdx,
    clip: Rect,
    curved: bool,
    slot: Option<u64>,
    warp: impl Fn(Pos2) -> Pos2,
) {
    let end = ui.painter().add(Shape::Noop);
    let layer = ui.layer_id();
    let ctx = ui.ctx();
    let taken: Vec<egui::epaint::ClippedShape> = ctx.graphics_mut(|g| {
        let list = g.entry(layer);
        (start.0..end.0)
            .map(|i| {
                let mut out = None;
                list.mutate_shape(egui::layers::ShapeIdx(i), |entry| {
                    out = Some(egui::epaint::ClippedShape {
                        clip_rect: entry.clip_rect,
                        shape: std::mem::replace(&mut entry.shape, Shape::Noop),
                    });
                });
                out.expect("shape in range")
            })
            .collect()
    });
    let painter = ui.painter().with_clip_rect(clip);
    // Most frames repaint a tile exactly as it was: the same shapes, bent
    // the same way. Then the meshes made last time are used again.
    let print = slot.and_then(|slot| {
        let mut hasher = egui::ahash::AHasher::default();
        let bounds = taken.iter().fold(Rect::NOTHING, |all, piece| {
            all.union(piece.shape.visual_bounding_rect())
        });
        let scale = ctx.pixels_per_point();
        scale.to_bits().hash(&mut hasher);
        ctx.fonts(|fonts| fonts.font_image_size()).hash(&mut hasher);
        (curved, clip.min.x.to_bits(), clip.min.y.to_bits()).hash(&mut hasher);
        (clip.max.x.to_bits(), clip.max.y.to_bits()).hash(&mut hasher);
        // The bend is known by where it puts a handful of points.
        if bounds.is_finite() {
            for (u, v) in [
                (0., 0.),
                (1., 0.),
                (0., 1.),
                (1., 1.),
                (0.5, 0.5),
                (0.3, 0.8),
            ] {
                let at = warp(bounds.min + egui::vec2(u, v) * bounds.size());
                (at.x.to_bits(), at.y.to_bits()).hash(&mut hasher);
            }
        }
        taken
            .iter()
            .all(|piece| print_shape(&piece.shape, &mut hasher))
            .then(|| (slot, hasher.finish()))
    });
    if let Some((slot, print)) = print {
        let kept = BENT.with_borrow(|bent| {
            bent.get(&slot)
                .filter(|(was, _)| *was == print)
                .map(|(_, meshes)| meshes.clone())
        });
        if let Some(meshes) = kept {
            for mesh in meshes {
                painter.add(Shape::Mesh(mesh));
            }
            return;
        }
    }
    let mut made = Vec::new();
    for piece in ctx.tessellate(taken, ctx.pixels_per_point()) {
        if let egui::epaint::Primitive::Mesh(mut mesh) = piece.primitive {
            if curved {
                refine(&mut mesh, 22.);
            }
            for vertex in &mut mesh.vertices {
                vertex.pos = warp(vertex.pos);
            }
            let mesh = Arc::new(mesh);
            painter.add(Shape::Mesh(mesh.clone()));
            made.push(mesh);
        }
    }
    if let Some((slot, print)) = print {
        BENT.with_borrow_mut(|bent| {
            // Rows long out of sight are let go.
            if bent.len() > 600 {
                bent.clear();
            }
            bent.insert(slot, (print, made));
        });
    }
}

/// Fingerprint and meshes of each tile, by row.
type Bent = std::collections::HashMap<u64, (u64, Vec<Arc<egui::Mesh>>)>;

thread_local! {
    /// The bent meshes of each tile as last painted, by the tile's row,
    /// with the fingerprint of what they were made from.
    static BENT: std::cell::RefCell<Bent> = std::cell::RefCell::new(Bent::new());
}

/// Add everything that decides how `shape` looks to `hasher`. False for the
/// few kinds that cannot be told apart this way, which are then not cached.
fn print_shape(shape: &Shape, hasher: &mut impl Hasher) -> bool {
    fn point(at: Pos2, hasher: &mut impl Hasher) {
        (at.x.to_bits(), at.y.to_bits()).hash(hasher);
    }
    fn stroke(stroke: &Stroke, hasher: &mut impl Hasher) {
        (stroke.width.to_bits(), stroke.color.to_array()).hash(hasher);
    }
    std::mem::discriminant(shape).hash(hasher);
    match shape {
        Shape::Noop => {}
        Shape::Vec(shapes) => {
            return shapes.iter().all(|shape| print_shape(shape, hasher));
        }
        Shape::Circle(circle) => {
            point(circle.center, hasher);
            (circle.radius.to_bits(), circle.fill.to_array()).hash(hasher);
            stroke(&circle.stroke, hasher);
        }
        Shape::Ellipse(ellipse) => {
            point(ellipse.center, hasher);
            point(ellipse.radius.to_pos2(), hasher);
            ellipse.fill.to_array().hash(hasher);
            stroke(&ellipse.stroke, hasher);
        }
        Shape::LineSegment { points, stroke: s } => {
            point(points[0], hasher);
            point(points[1], hasher);
            stroke(s, hasher);
        }
        Shape::Path(path) => {
            match &path.stroke.color {
                egui::epaint::ColorMode::Solid(color) => color.to_array().hash(hasher),
                // A stroke shaded by a function is known by the colours
                // it gives across the path.
                egui::epaint::ColorMode::UV(shade) => {
                    let bounds = Rect::from_points(&path.points);
                    for (u, v) in [
                        (0., 0.),
                        (1., 0.),
                        (0., 1.),
                        (1., 1.),
                        (0.5, 0.5),
                        (0.5, 0.),
                    ] {
                        let at = bounds.min + egui::vec2(u, v) * bounds.size();
                        shade(bounds, at).to_array().hash(hasher);
                    }
                }
            }
            path.points.len().hash(hasher);
            for at in &path.points {
                point(*at, hasher);
            }
            (path.closed, path.fill.to_array()).hash(hasher);
            path.stroke.width.to_bits().hash(hasher);
            std::mem::discriminant(&path.stroke.kind).hash(hasher);
        }
        Shape::Rect(rect) => {
            point(rect.rect.min, hasher);
            point(rect.rect.max, hasher);
            let r = rect.corner_radius;
            (r.nw, r.ne, r.sw, r.se, rect.fill.to_array()).hash(hasher);
            stroke(&rect.stroke, hasher);
            std::mem::discriminant(&rect.stroke_kind).hash(hasher);
            (rect.round_to_pixels, rect.blur_width.to_bits()).hash(hasher);
            if let Some(brush) = &rect.brush {
                brush.fill_texture_id.hash(hasher);
                point(brush.uv.min, hasher);
                point(brush.uv.max, hasher);
            }
        }
        Shape::Text(text) => {
            point(text.pos, hasher);
            text.galley.job.hash(hasher);
            stroke(&text.underline, hasher);
            text.fallback_color.to_array().hash(hasher);
            text.override_text_color.map(|c| c.to_array()).hash(hasher);
            (text.opacity_factor.to_bits(), text.angle.to_bits()).hash(hasher);
        }
        Shape::Mesh(mesh) => {
            (mesh.texture_id, mesh.indices.len(), mesh.vertices.len()).hash(hasher);
            mesh.indices.hash(hasher);
            for vertex in &mesh.vertices {
                point(vertex.pos, hasher);
                point(vertex.uv, hasher);
                vertex.color.to_array().hash(hasher);
            }
        }
        _ => return false,
    }
    true
}

/// A keyboard key: small, chunky, unmistakably pressable. Returns its width.
pub fn paint_keycap(ui: &Ui, left_center: Pos2, text: &str, opacity: f32) -> f32 {
    let galley = line(ui, text, font_bold(11.), fade(INK, opacity), 200.);
    let w = (galley.size().x + 12.).max(22.);
    let rect = Rect::from_min_size(left_center - Vec2::new(0., 10.), Vec2::new(w, 19.));
    let mut slab = Slab::new(rect, 5., fade(rgb(44, 53, 78), opacity));
    slab.rim_top = Color32::from_white_alpha((70. * opacity) as u8);
    slab.edge = fade(rgb(8, 11, 20), opacity);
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

pub fn hash01(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.
}

/// The stage: deep space lit by the focused item's colour, with slow dust
/// drifting at different depths.
pub fn paint_backdrop(p: &egui::Painter, rect: Rect, time: f64, ambient: Color32, dust: bool) {
    paint_vertical_gradient(p, rect, bg_top(), bg_deep());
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
        fade(mix(ambient, accent_violet(), 0.6), 0.24),
    );
    let t = time as f32;
    for i in 0..if dust { 34u32 } else { 0 } {
        let depth = hash01(i * 3 + 1);
        let size = 0.8 + depth * 1.9;
        let x = rect.left()
            + (hash01(i * 3 + 2) * w + (t * (0.25 + depth * 0.5) + i as f32).sin() * 14.)
                .rem_euclid(w);
        let travel = rect.height() + 40.;
        let y = rect.bottom() + 20.
            - (hash01(i * 3 + 3) * travel + t * (3. + depth * 9.)).rem_euclid(travel);
        let twinkle = 0.55 + 0.45 * (t * (0.4 + depth) + i as f32 * 1.7).sin();
        let color = fade(
            mix(ambient, Color32::WHITE, 0.55),
            (0.09 + depth * 0.22) * twinkle,
        );
        paint_radial_glow(p, Pos2::new(x, y), size * 3.2, color);
        p.circle_filled(Pos2::new(x, y), size * 0.5, color);
    }
    let floor = Rect::from_min_max(
        Pos2::new(rect.left(), rect.bottom() - 120.),
        rect.right_bottom(),
    );
    paint_vertical_gradient(
        p,
        floor,
        Color32::TRANSPARENT,
        Color32::from_black_alpha(120),
    );
    p.rect_stroke(
        rect,
        8.,
        Stroke::new(1.0_f32, Color32::from_white_alpha(22)),
        egui::StrokeKind::Inside,
    );
}

#[cfg(test)]
mod scheme_tests {
    use super::*;

    #[test]
    fn the_first_scheme_changes_nothing() {
        for colour in [ACCENT_CYAN, BG_DEEP, ACCENT_GOLD, INK] {
            assert_eq!(recolor(Scheme::Ocean, colour), colour);
        }
    }

    #[test]
    fn only_the_blues_turn() {
        for scheme in Scheme::ALL {
            assert_eq!(recolor(scheme, ACCENT_GOLD), ACCENT_GOLD);
            assert_eq!(recolor(scheme, ACCENT_RED), ACCENT_RED);
            assert_eq!(recolor(scheme, Color32::WHITE), Color32::WHITE);
        }
        let [r, g, b, _] = recolor(Scheme::Ember, ACCENT_CYAN).to_array();
        assert!(r > g && g > b, "ember is orange: {r} {g} {b}");
    }
}
