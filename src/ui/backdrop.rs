//! What drifts behind the stage. Every effect is a pure function of time:
//! each particle's path comes from a hash of its index, so nothing is stored
//! and the same code paints the window and the thumbnails in the settings.
use super::theme::*;
use crate::model::Backdrop;
use egui::{pos2, vec2, Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};
use std::f32::consts::TAU;

/// The whole backdrop: the lit stage, then whatever is in the air.
pub fn paint(p: &Painter, rect: Rect, time: f64, ambient: Color32, kind: Backdrop) {
    let ambient = match hue(kind) {
        Some(hue) => mix(ambient, hue, 0.5),
        None => ambient,
    };
    paint_backdrop(p, rect, time, ambient, kind == Backdrop::Dust);
    paint_effect(p, rect, time, kind);
}

/// The colour an effect lends the stage lighting.
fn hue(kind: Backdrop) -> Option<Color32> {
    Some(match kind {
        Backdrop::Leaves => rgb(230, 130, 40),
        Backdrop::Cinders => rgb(240, 80, 30),
        Backdrop::Blossoms => rgb(240, 150, 190),
        Backdrop::Aurora => rgb(60, 220, 150),
        Backdrop::Rain => rgb(90, 130, 170),
        Backdrop::Matrix => rgb(40, 200, 90),
        Backdrop::Neon => rgb(220, 60, 220),
        Backdrop::Nebula => rgb(130, 90, 240),
        Backdrop::Circuit => rgb(40, 150, 255),
        Backdrop::DeepSea => rgb(20, 150, 180),
        Backdrop::Gold => rgb(230, 180, 70),
        Backdrop::None | Backdrop::Dust | Backdrop::Snow => return None,
    })
}

struct Field<'a> {
    p: &'a Painter,
    r: Rect,
    t: f32,
    /// Particle count relative to a full window, so thumbnails stay sparse.
    density: f32,
}

impl Field<'_> {
    fn count(&self, full: usize) -> u32 {
        ((full as f32 * self.density).ceil() as u32).max(4)
    }

    /// A number from 0 to 1 that particle `i` keeps for life.
    fn own(&self, i: u32, k: u32) -> f32 {
        hash01(i.wrapping_mul(17).wrapping_add(k))
    }

    /// Where particle `i` is: moving at `vy` pixels a second (down if
    /// positive), wandering `sway` pixels either side, wrapping round.
    fn drift(&self, i: u32, vy: f32, sway: f32) -> Pos2 {
        let (w, h) = (self.r.width(), self.r.height() + 60.);
        let wander = (self.t * (0.3 + self.own(i, 3)) + i as f32).sin() * sway;
        pos2(
            self.r.left() + (self.own(i, 1) * w + wander).rem_euclid(w),
            self.r.top() - 30. + (self.own(i, 2) * h + self.t * vy).rem_euclid(h),
        )
    }

    fn glow(&self, at: Pos2, r: f32, color: Color32) {
        paint_radial_glow(self.p, at, r, color);
    }

    /// A petal or leaf: a pointed oval turned to `angle`, tumbling by `flip`.
    fn blade(&self, at: Pos2, len: f32, angle: f32, flip: f32, color: Color32) {
        let (along, across) = (
            Vec2::angled(angle) * len,
            Vec2::angled(angle).rot90() * len * 0.42 * flip,
        );
        self.p.add(Shape::convex_polygon(
            vec![
                at - along,
                at - along * 0.4 + across,
                at + along * 0.5 + across * 0.8,
                at + along,
                at + along * 0.5 - across * 0.8,
                at - along * 0.4 - across,
            ],
            color,
            Stroke::NONE,
        ));
    }
}

/// Just the particles, for a backdrop that is already lit.
pub fn paint_effect(p: &Painter, rect: Rect, time: f64, kind: Backdrop) {
    let density = (rect.area() / (1000. * 640.)).sqrt().clamp(0.12, 1.6);
    let f = Field {
        p,
        r: rect,
        t: time as f32,
        density,
    };
    let (t, w, h) = (f.t, rect.width(), rect.height());
    let c = rect.center();
    match kind {
        Backdrop::None | Backdrop::Dust => {}
        Backdrop::Snow => {
            for i in 0..f.count(80) {
                let depth = f.own(i, 4);
                let at = f.drift(i, 14. + 30. * depth, 16.);
                let size = 0.8 + 2.6 * depth * depth;
                let ink = Color32::from_white_alpha((40. + 130. * depth) as u8);
                if size > 2. {
                    f.glow(at, size * 3., fade(ink, 0.5));
                }
                p.circle_filled(at, size, ink);
            }
        }
        Backdrop::Leaves | Backdrop::Blossoms => {
            let leaves = kind == Backdrop::Leaves;
            let palette: [Color32; 4] = if leaves {
                [
                    (226, 120, 30),
                    (240, 170, 50),
                    (190, 70, 30),
                    (210, 140, 40),
                ]
            } else {
                [
                    (255, 190, 215),
                    (250, 160, 195),
                    (255, 225, 235),
                    (240, 140, 180),
                ]
            }
            .map(|(r, g, b)| Color32::from_rgb(r, g, b));
            for i in 0..f.count(if leaves { 24 } else { 34 }) {
                let depth = f.own(i, 4);
                let at = f.drift(
                    i,
                    if leaves {
                        26. + 34. * depth
                    } else {
                        16. + 22. * depth
                    },
                    46.,
                );
                let spin = t * (0.5 + 1.3 * f.own(i, 5)) + i as f32;
                let color = fade(palette[(i % 4) as usize], 0.3 + 0.5 * depth);
                let len = if leaves {
                    5. + 7. * depth
                } else {
                    3. + 4. * depth
                };
                f.blade(
                    at,
                    len,
                    spin * 0.6,
                    (spin * 1.7).cos().abs().max(0.25),
                    color,
                );
                if leaves {
                    let vein = Vec2::angled(spin * 0.6) * len;
                    p.line_segment(
                        [at - vein, at + vein],
                        Stroke::new(0.8_f32, fade(Color32::BLACK, 0.2)),
                    );
                }
            }
        }
        Backdrop::Cinders => {
            paint_ellipse_glow(
                p,
                rect.center_bottom() + vec2(0., 30.),
                vec2(w * 0.7, h * 0.34),
                Color32::from_rgba_unmultiplied(255, 80, 20, 46),
            );
            for i in 0..f.count(70) {
                let heat = f.own(i, 4);
                let at = f.drift(i, -(30. + 70. * heat), 22.);
                // Sparks cool as they climb.
                let cool = 1. - (at.y - rect.top()) / h;
                let flicker = 0.6 + 0.4 * (t * (6. + 9. * heat) + i as f32).sin();
                let ink = fade(
                    mix(rgb(255, 200, 90), rgb(220, 50, 20), cool),
                    (1. - 0.8 * cool) * flicker,
                );
                f.glow(at, 5. + 5. * heat, fade(ink, 0.35));
                p.line_segment(
                    [at, at + vec2((t + i as f32).sin() * 1.5, 3. + 5. * heat)],
                    Stroke::new(1.0_f32 + heat, ink),
                );
            }
        }
        Backdrop::Aurora => {
            for i in 0..f.count(40) {
                let at = pos2(
                    rect.left() + f.own(i, 1) * w,
                    rect.top() + f.own(i, 2) * h * 0.7,
                );
                let twinkle = 0.4 + 0.6 * (t * (0.5 + f.own(i, 3)) + i as f32).sin().abs();
                p.circle_filled(at, 0.9, Color32::from_white_alpha((90. * twinkle) as u8));
            }
            // Curtains of light: each a band whose hem waves and whose top fades out.
            for (band, color) in [(60, 230, 150), (50, 200, 210), (150, 90, 230)]
                .into_iter()
                .enumerate()
            {
                let color = Color32::from_rgb(color.0, color.1, color.2);
                let phase = band as f32 * 2.1;
                const N: usize = 48;
                let mut mesh = egui::Mesh::default();
                for i in 0..=N {
                    let u = i as f32 / N as f32;
                    let wave = (u * 5. + t * 0.22 + phase).sin() * 0.5
                        + (u * 11. - t * 0.13 + phase).sin() * 0.25;
                    let hem = rect.top() + h * (0.42 + 0.1 * band as f32 + 0.1 * wave);
                    let tall = h * (0.3 + 0.08 * (u * 7. + t * 0.3 + phase).sin());
                    let x = rect.left() + u * w;
                    let shimmer = 0.6 + 0.4 * (u * 40. + t * 0.9 + phase).sin();
                    mesh.colored_vertex(pos2(x, hem - tall), Color32::TRANSPARENT);
                    mesh.colored_vertex(pos2(x, hem - tall * 0.25), fade(color, 0.2 * shimmer));
                    mesh.colored_vertex(pos2(x, hem), Color32::TRANSPARENT);
                }
                for i in 0..N as u32 {
                    let q = i * 3;
                    for k in [q, q + 1] {
                        mesh.add_triangle(k, k + 1, k + 3);
                        mesh.add_triangle(k + 1, k + 4, k + 3);
                    }
                }
                p.add(Shape::mesh(mesh));
            }
        }
        Backdrop::Rain => {
            let slant = vec2(-0.2, 1.);
            for i in 0..f.count(110) {
                let depth = f.own(i, 4);
                let at = f.drift(i, 420. + 480. * depth, 0.) + vec2(-0.2 * f.own(i, 2) * h, 0.);
                let at = pos2(rect.left() + (at.x - rect.left()).rem_euclid(w), at.y);
                p.line_segment(
                    [at, at + slant * (9. + 14. * depth)],
                    Stroke::new(
                        1.0_f32,
                        Color32::from_rgba_unmultiplied(170, 200, 235, (22. + 44. * depth) as u8),
                    ),
                );
            }
            // Rings spread where drops land on the floor of the stage.
            for i in 0..f.count(12) {
                let life = (t / (1.6 + f.own(i, 3)) + f.own(i, 4)).fract();
                let lap = (t / (1.6 + f.own(i, 3)) + f.own(i, 4)).floor() as u32;
                let at = pos2(
                    rect.left() + hash01((i * 31).wrapping_add(lap.wrapping_mul(7))) * w,
                    rect.bottom()
                        - 16.
                        - hash01((i * 37).wrapping_add(lap.wrapping_mul(5))) * h * 0.2,
                );
                p.add(egui::epaint::EllipseShape::stroke(
                    at,
                    vec2(30., 8.) * life,
                    Stroke::new(
                        1.0_f32,
                        Color32::from_rgba_unmultiplied(170, 205, 240, (70. * (1. - life)) as u8),
                    ),
                ));
            }
        }
        Backdrop::Matrix => {
            // Columns of code at every depth: near ones large, bright and
            // quick, far ones small and faint, all drawn in toward a
            // vanishing point above the middle.
            const GLYPHS: [&str; 40] = [
                "0", "1", "2", "3", "4", "5", "7", "8", "9", "A", "C", "E", "F", "H", "K", "M",
                "N", "R", "T", "X", "Y", "Z", "+", "-", "=", "*", "<", ">", "/", "\\", "|", ":",
                ";", "#", "$", "%", "&", "?", "!", "@",
            ];
            const SIZES: [f32; 5] = [8., 10., 13., 17., 22.];
            let vanish = pos2(c.x, rect.top() + h * 0.3);
            let mut columns: Vec<u32> = (0..f.count(64)).collect();
            columns.sort_by(|a, b| f.own(*a, 5).total_cmp(&f.own(*b, 5)));
            for col in columns {
                let depth = f.own(col, 5);
                let level = ((depth * depth * SIZES.len() as f32) as usize).min(SIZES.len() - 1);
                let size = SIZES[level];
                let cell = size * 1.15;
                // Far columns crowd toward the vanishing point.
                let spread = 0.45 + 0.75 * depth;
                let x = vanish.x + (f.own(col, 1) - 0.5) * w * 1.5 * spread;
                if x < rect.left() - size || x > rect.right() + size {
                    continue;
                }
                let rows = (h / cell) as i32 + 26;
                let speed = (2.5 + 7. * f.own(col, 2)) * (0.5 + depth);
                let head = (f.own(col, 3) * rows as f32 + t * speed).rem_euclid(rows as f32);
                let tail = 7 + (f.own(col, 4) * 12.) as i32;
                let strength = 0.16 + 0.84 * depth * depth;
                for k in 0..tail {
                    let row = head as i32 - k;
                    let y = rect.top() - cell + row as f32 * cell;
                    if y < rect.top() - cell || y > rect.bottom() {
                        continue;
                    }
                    // Symbols change now and then, quickest at the head.
                    let beat = (t * if k < 2 { 9. } else { 1.5 } + f.own(col, 6) * 9.) as u32;
                    let pick = hash01(
                        col.wrapping_mul(131)
                            ^ (row as u32).wrapping_mul(17)
                            ^ beat.wrapping_mul(7919),
                    );
                    let glyph =
                        GLYPHS[((pick * GLYPHS.len() as f32) as usize).min(GLYPHS.len() - 1)];
                    let shade = 4 - (k * 5 / tail).min(4);
                    let ink = if k == 0 {
                        Color32::from_rgba_unmultiplied(205, 255, 220, (210. * strength) as u8)
                    } else {
                        Color32::from_rgba_unmultiplied(
                            40,
                            225,
                            110,
                            ((16 + shade * 26) as f32 * strength) as u8,
                        )
                    };
                    if k == 0 && level >= 3 {
                        f.glow(
                            pos2(x, y + size * 0.5),
                            size * 1.6,
                            Color32::from_rgba_unmultiplied(60, 255, 140, 40),
                        );
                    }
                    p.text(
                        pos2(x, y),
                        egui::Align2::CENTER_TOP,
                        glyph,
                        egui::FontId::monospace(size),
                        ink,
                    );
                }
            }
        }
        Backdrop::Neon => {
            let lights = [
                (255, 60, 200),
                (60, 220, 255),
                (150, 90, 255),
                (255, 120, 60),
            ]
            .map(|(r, g, b)| Color32::from_rgb(r, g, b));
            for i in 0..f.count(8) {
                // Light trails streak across on a shared slant.
                let color = lights[(i % 4) as usize];
                let dir = vec2(1., -0.34).normalized();
                let lane = rect.top() + f.own(i, 1) * h * 1.3;
                let run =
                    (f.own(i, 2) + t * (0.05 + 0.1 * f.own(i, 3))).fract() * (w + 400.) - 200.;
                let at = pos2(rect.left() + run, lane - run * 0.34);
                let len = 60. + 120. * f.own(i, 4);
                p.line_segment(
                    [at, at + dir * len],
                    Stroke::new(3.0_f32, fade(color, 0.08)),
                );
                p.line_segment(
                    [at + dir * len * 0.3, at + dir * len],
                    Stroke::new(1.2_f32, fade(color, 0.5)),
                );
            }
            for i in 0..f.count(46) {
                let depth = f.own(i, 4);
                let at = f.drift(i, -(4. + 12. * depth), 26.);
                let color = lights[(i % 4) as usize];
                let pulse = 0.5 + 0.5 * (t * (0.6 + depth) + i as f32 * 1.3).sin();
                let size = 1.5 + 9. * depth * depth;
                f.glow(at, size * 2.4, fade(color, 0.12 + 0.16 * pulse));
                p.circle_filled(
                    at,
                    size * 0.45,
                    fade(color, 0.25 + 0.4 * pulse * (1. - depth)),
                );
            }
        }
        Backdrop::Nebula => {
            for (dx, dy, r, color) in [
                (-0.12, 0.05, 0.55, (120, 70, 230)),
                (0.14, -0.06, 0.45, (60, 110, 240)),
                (0.0, 0.0, 0.26, (240, 150, 220)),
            ] {
                paint_ellipse_glow(
                    p,
                    c + vec2(dx * w, dy * h),
                    vec2(w * r, h * r * 0.7),
                    Color32::from_rgba_unmultiplied(color.0, color.1, color.2, 40),
                );
            }
            // Stars wind round two arms, the inner ones quickest.
            for i in 0..f.count(150) {
                let along = f.own(i, 1);
                let reach = 0.06 + 0.6 * along;
                let turn = (i % 2) as f32 * TAU * 0.5
                    + along * 5.5
                    + (f.own(i, 2) - 0.5) * 0.9
                    + t * 0.03 / (0.3 + along);
                let at = c + vec2(turn.cos() * w, turn.sin() * h * 0.62) * reach;
                let twinkle = 0.45 + 0.55 * (t * (0.5 + f.own(i, 3) * 1.5) + i as f32).sin().abs();
                let color = mix(rgb(255, 220, 240), rgb(150, 170, 255), along);
                let size = 0.6 + 1.5 * f.own(i, 4).powi(3);
                if size > 1.4 {
                    f.glow(at, size * 4., fade(color, 0.3 * twinkle));
                }
                p.circle_filled(at, size, fade(color, 0.75 * twinkle));
            }
        }
        Backdrop::Circuit => {
            let trace = rgb(60, 170, 255);
            for i in 0..f.count(22) {
                // Each trace leaves the middle, runs out and turns once or twice.
                let side = if i % 2 == 0 { 1. } else { -1. };
                let lane = (f.own(i, 1) - 0.5) * h * 0.9;
                let start = c + vec2(side * w * 0.07, lane * 0.3);
                let bend = c + vec2(side * w * (0.14 + 0.16 * f.own(i, 2)), lane * 0.3);
                let slope = c + vec2(bend.x - c.x + side * (lane * 0.7).abs(), lane);
                let end = pos2(c.x + side * w * (0.36 + 0.2 * f.own(i, 3)), slope.y);
                let path = [start, bend, slope, end];
                p.add(Shape::line(
                    path.to_vec(),
                    Stroke::new(1.0_f32, fade(trace, 0.16)),
                ));
                p.circle_stroke(end, 2.5, Stroke::new(1.0_f32, fade(trace, 0.35)));
                // A pulse of current runs the length of it.
                let lengths = [
                    path[0].distance(path[1]),
                    path[1].distance(path[2]),
                    path[2].distance(path[3]),
                ];
                let total: f32 = lengths.iter().sum();
                let mut left = (f.own(i, 4) + t * (0.12 + 0.2 * f.own(i, 5))).fract() * total;
                for (k, len) in lengths.iter().enumerate() {
                    if left <= *len {
                        let at = path[k] + (path[k + 1] - path[k]) * (left / len.max(1.));
                        f.glow(at, 9., fade(trace, 0.5));
                        p.circle_filled(at, 1.6, mix(trace, Color32::WHITE, 0.6));
                        break;
                    }
                    left -= len;
                }
            }
        }
        Backdrop::DeepSea => {
            // Shafts of light from the surface.
            for i in 0..4u32 {
                let x =
                    rect.left() + w * (0.15 + 0.23 * i as f32) + (t * 0.1 + i as f32).sin() * 30.;
                let mut mesh = egui::Mesh::default();
                let lit = Color32::from_rgba_unmultiplied(90, 220, 235, 15);
                mesh.colored_vertex(pos2(x, rect.top()), lit);
                mesh.colored_vertex(pos2(x + 50., rect.top()), lit);
                mesh.colored_vertex(pos2(x - 80., rect.bottom()), Color32::TRANSPARENT);
                mesh.colored_vertex(pos2(x - 240., rect.bottom()), Color32::TRANSPARENT);
                mesh.indices = vec![0, 1, 2, 0, 2, 3];
                p.add(Shape::mesh(mesh));
            }
            for i in 0..f.count(28) {
                let pulse = 0.5 + 0.5 * (t * (0.4 + f.own(i, 3)) + i as f32 * 2.1).sin();
                let at = f.drift(i, -3., 30.);
                let color = mix(rgb(40, 230, 220), rgb(90, 150, 255), f.own(i, 4));
                f.glow(at, 10. + 8. * pulse, fade(color, 0.2 * pulse));
                p.circle_filled(at, 1.2, fade(color, 0.7 * pulse));
            }
            for i in 100..100 + f.count(26) {
                let size = 2. + 7. * f.own(i, 4).powi(2);
                let at = f.drift(i, -(12. + 5. * size), 10.);
                p.circle_stroke(
                    at,
                    size,
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(170, 235, 245, 70)),
                );
                p.circle_filled(
                    at - vec2(size * 0.35, size * 0.4),
                    size * 0.2,
                    Color32::from_white_alpha(110),
                );
            }
        }
        Backdrop::Gold => {
            // Dust carried on a slow current across the stage.
            for i in 0..f.count(190) {
                let u = (f.own(i, 1) + t * (0.012 + 0.02 * f.own(i, 2))).fract();
                let spread = (f.own(i, 3) - 0.5) * (f.own(i, 4) - 0.5) * 4.;
                let flow = (u * 5. - t * 0.2).sin() * 0.16 + (u * 2.2 + 1.).sin() * 0.12;
                let at = pos2(
                    rect.left() + u * w,
                    c.y + h * (flow + spread * 0.26 * (0.4 + (u * 3.1).sin().abs())),
                );
                let twinkle = (t * (1. + 3. * f.own(i, 5)) + i as f32).sin().abs();
                let color = mix(rgb(200, 150, 50), rgb(255, 235, 170), twinkle);
                let size = 0.5 + 1.3 * f.own(i, 6).powi(3);
                if size > 1.2 {
                    f.glow(at, 6., fade(color, 0.3 * twinkle));
                }
                p.circle_filled(at, size, fade(color, 0.25 + 0.6 * twinkle));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every backdrop paints at any moment and at thumbnail size without
    /// panicking, and all but "none" actually draw something.
    #[test]
    fn every_backdrop_paints() {
        let ctx = egui::Context::default();
        for kind in Backdrop::ALL {
            for (size, time) in [(vec2(1000., 640.), 0.), (vec2(110., 50.), 1234.5)] {
                let mut drew = 0;
                let _ = ctx.run(egui::RawInput::default(), |ctx| {
                    let layer = egui::LayerId::background();
                    let p = ctx.layer_painter(layer);
                    let before = p.add(Shape::Noop).0;
                    paint_effect(&p, Rect::from_min_size(pos2(0., 0.), size), time, kind);
                    drew = p.add(Shape::Noop).0 - before - 1;
                });
                assert_eq!(
                    drew > 0,
                    !matches!(kind, Backdrop::None | Backdrop::Dust),
                    "{kind:?}"
                );
            }
        }
    }
}
