use crate::ui::theme::{
    paint_3d_pill, paint_radial_glow, paint_vertical_gradient, ACCENT_BLUE, ACCENT_CYAN,
    ACCENT_GOLD, ACCENT_VIOLET,
};
use egui::{
    Align2, Color32, Context, CornerRadius, FontId, Key, Order, Pos2, Rect, RichText, Sense,
    Stroke, TextureHandle, TextureOptions, Ui, Vec2,
};

pub struct AboutModalState {
    pub open: bool,
    icon_tex: Option<TextureHandle>,
    copied_until: f64,
}

impl AboutModalState {
    pub fn new() -> Self {
        Self {
            open: false,
            icon_tex: None,
            copied_until: 0.0,
        }
    }

    pub fn toggle(&mut self) {
        self.open = !self.open;
    }

    pub fn show(
        &mut self,
        ctx: &Context,
        available_count: usize,
        running_count: usize,
        desktop_count: usize,
    ) {
        if !self.open {
            return;
        }

        // Keep 3D hero animation silky smooth while About box is open
        ctx.request_repaint();

        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.open = false;
            return;
        }

        if self.icon_tex.is_none() {
            let bytes = include_bytes!("../../sivel.ico");
            if let Ok(img) = image::load_from_memory(bytes) {
                let rgba = img.into_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                let color_img = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                self.icon_tex =
                    Some(ctx.load_texture("about_sivel_icon_hd", color_img, TextureOptions::LINEAR));
            }
        }

        let screen = ctx.screen_rect();
        let time = ctx.input(|i| i.time);

        // Full-screen obsidian scrim backdrop
        egui::Area::new(egui::Id::new("swivl_about_scrim"))
            .order(Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter()
                    .rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(4, 7, 14, 195));
                if resp.clicked() {
                    self.open = false;
                }
            });

        let modal_w = 540.0_f32.min(screen.width() - 32.0);
        let mut close_clicked = false;

        egui::Area::new(egui::Id::new("swivl_about_card"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                // Sculpted 3D modal shell
                let frame = egui::Frame::new()
                    .fill(Color32::from_rgb(14, 18, 30))
                    .stroke(Stroke::new(
                        1.2_f32,
                        Color32::from_rgba_unmultiplied(110, 175, 255, 110),
                    ))
                    .corner_radius(CornerRadius::same(18))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 18],
                        blur: 42,
                        spread: 6,
                        color: Color32::from_rgba_unmultiplied(0, 0, 0, 210),
                    })
                    .inner_margin(egui::Margin::same(0));

                frame.show(ui, |ui| {
                    ui.set_width(modal_w);

                    // 1. Live Interactive 3D Hero Stage
                    let hero_h = 195.0;
                    let (hero_rect, hero_resp) =
                        ui.allocate_exact_size(Vec2::new(modal_w, hero_h), Sense::hover());
                    paint_3d_hero_stage(
                        ui.painter(),
                        hero_rect,
                        time,
                        hero_resp.hover_pos(),
                        self.icon_tex.as_ref(),
                    );

                    // 2. Content Body
                    egui::Frame::new()
                        .inner_margin(egui::Margin::symmetric(24, 18))
                        .show(ui, |ui| {
                            // Title & Version Row
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("SWIVL")
                                        .size(26.0)
                                        .strong()
                                        .color(Color32::WHITE),
                                );
                                ui.add_space(6.0);
                                pill_tag(ui, "v0.1.0", Color32::from_rgb(28, 52, 92), ACCENT_CYAN);
                                pill_tag(
                                    ui,
                                    "NATIVE WIN32 • RUST",
                                    Color32::from_rgb(44, 34, 78),
                                    Color32::from_rgb(195, 165, 255),
                                );
                            });

                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(
                                    "Precision Command Launcher, MRU Task Switcher, Virtual Desktop Studio & Power Control.",
                                )
                                .size(13.0)
                                .color(Color32::from_rgb(175, 190, 220)),
                            );

                            ui.add_space(16.0);

                            // 3D Live Telemetry Cards
                            ui.columns(3, |cols| {
                                stat_card(
                                    &mut cols[0],
                                    "INDEXED TARGETS",
                                    &available_count.to_string(),
                                    "Apps, scripts & applets",
                                    ACCENT_CYAN,
                                );
                                stat_card(
                                    &mut cols[1],
                                    "ACTIVE WINDOWS",
                                    &format!("{running_count}  •  {desktop_count} VD"),
                                    "Live MRU & Desktops",
                                    ACCENT_VIOLET,
                                );
                                stat_card(
                                    &mut cols[2],
                                    "RENDER ENGINE",
                                    "egui 3D",
                                    "Virtualized 60+ FPS",
                                    ACCENT_GOLD,
                                );
                            });

                            ui.add_space(14.0);

                            // Keyboard Mastery Panel
                            egui::Frame::new()
                                .fill(Color32::from_rgb(10, 13, 23))
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    Color32::from_rgba_unmultiplied(90, 120, 175, 55),
                                ))
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(egui::Margin::symmetric(14, 10))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new("KEYBOARD WORKFLOW")
                                            .size(10.5)
                                            .strong()
                                            .color(Color32::from_rgb(130, 155, 200)),
                                    );
                                    ui.add_space(6.0);
                                    ui.horizontal_wrapped(|ui| {
                                        keycap_hint(ui, "Tab", "Switch View");
                                        keycap_hint(ui, "↑↓ / PgUp·Dn", "Navigate");
                                        keycap_hint(ui, "Ctrl+Home/End", "Jump");
                                        keycap_hint(ui, "Enter", "Launch / Focus");
                                        keycap_hint(ui, "F12", "Power Menu");
                                        keycap_hint(ui, "Del", "Close App");
                                    });
                                });

                            ui.add_space(16.0);

                            // Footer Bar
                            ui.horizontal(|ui| {
                                let copied = time < self.copied_until;
                                let copy_label = if copied {
                                    "✓ Diagnostics Copied"
                                } else {
                                    "Copy Diagnostics"
                                };
                                if sculpted_button(
                                    ui,
                                    copy_label,
                                    Vec2::new(145.0, 34.0),
                                    Color32::from_rgb(28, 36, 56),
                                    Color32::from_rgba_unmultiplied(120, 160, 230, 110),
                                ) {
                                    let diag = format!(
                                        "Swivl v0.1.0 | OS: Windows (Native Win32) | Indexed: {available_count} | Running: {running_count} | Virtual Desktops: {desktop_count}"
                                    );
                                    ctx.copy_text(diag);
                                    self.copied_until = time + 2.2;
                                }

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if sculpted_button(
                                            ui,
                                            "Close  (Esc)",
                                            Vec2::new(124.0, 34.0),
                                            Color32::from_rgb(44, 98, 196),
                                            ACCENT_CYAN,
                                        ) {
                                            close_clicked = true;
                                        }
                                    },
                                );
                            });
                        });
                });
            });

        if close_clicked {
            self.open = false;
        }
    }
}

fn pill_tag(ui: &mut Ui, text: &str, bg: Color32, fg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .stroke(Stroke::new(
            1.0_f32,
            Color32::from_rgba_unmultiplied(fg.r(), fg.g(), fg.b(), 120),
        ))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(10.5).strong().color(fg));
        });
}

fn stat_card(ui: &mut Ui, label: &str, value: &str, sub: &str, accent: Color32) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 72.0), Sense::hover());
    let painter = ui.painter();

    // 3D mini slab
    painter.rect_filled(
        rect.translate(Vec2::new(0.0, 3.0)),
        10.0,
        Color32::from_rgb(8, 10, 18),
    );
    painter.rect_filled(rect, 10.0, Color32::from_rgb(20, 26, 42));
    painter.rect_stroke(
        rect,
        10.0,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 90)),
        egui::StrokeKind::Inside,
    );
    // Top specular accent line
    painter.line_segment(
        [
            Pos2::new(rect.left() + 10.0, rect.top() + 1.0),
            Pos2::new(rect.right() - 10.0, rect.top() + 1.0),
        ],
        Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 180)),
    );

    let inner = rect.shrink2(Vec2::new(10.0, 8.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
    child.vertical(|ui| {
        ui.label(
            RichText::new(label)
                .size(9.5)
                .strong()
                .color(Color32::from_rgb(135, 155, 195)),
        );
        ui.add_space(2.0);
        ui.label(RichText::new(value).size(16.0).strong().color(Color32::WHITE));
        ui.label(RichText::new(sub).size(10.5).color(Color32::from_rgb(130, 145, 175)));
    });
}

fn keycap_hint(ui: &mut Ui, key: &str, desc: &str) {
    egui::Frame::new()
        .fill(Color32::from_rgb(26, 33, 52))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(65, 82, 120)))
        .corner_radius(CornerRadius::same(5))
        .inner_margin(egui::Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(key).size(10.5).strong().color(ACCENT_CYAN));
        });
    ui.label(RichText::new(desc).size(11.0).color(Color32::from_rgb(170, 185, 212)));
    ui.add_space(6.0);
}

fn sculpted_button(
    ui: &mut Ui,
    label: &str,
    size: Vec2,
    base: Color32,
    border: Color32,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hovered = resp.hovered();
    let lift = if hovered { -1.0 } else { 0.0 };
    let draw_rect = rect.translate(Vec2::new(0.0, lift));
    paint_3d_pill(ui.painter(), draw_rect, base, border, hovered, 9.0);
    ui.painter().text(
        draw_rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(13.0),
        Color32::WHITE,
    );
    resp.clicked()
}

/// Real-time 3D perspective projection of a rotating crystal icosahedron,
/// dual gyroscopic rings, orbiting particles, and floating `sivel.ico` medallion.
fn paint_3d_hero_stage(
    painter: &egui::Painter,
    rect: Rect,
    time: f64,
    hover_pos: Option<Pos2>,
    icon_tex: Option<&TextureHandle>,
) {
    let clip = painter.with_clip_rect(rect);

    // Rich cosmic stage gradient
    paint_vertical_gradient(
        &clip,
        rect,
        Color32::from_rgb(13, 21, 44),
        Color32::from_rgb(14, 18, 30),
    );

    let center = rect.center();
    let t = time as f32;

    // Interactive mouse tilt
    let (tilt_x, tilt_y) = if let Some(pos) = hover_pos {
        let dx = ((pos.x - center.x) / (rect.width() * 0.5)).clamp(-1.0, 1.0);
        let dy = ((pos.y - center.y) / (rect.height() * 0.5)).clamp(-1.0, 1.0);
        (dy * 0.45, dx * 0.55)
    } else {
        (0.0, 0.0)
    };

    // Ambient volumetric bloom behind crystal
    paint_radial_glow(
        &clip,
        center,
        125.0,
        Color32::from_rgba_unmultiplied(70, 145, 255, 65),
    );
    paint_radial_glow(
        &clip,
        center + Vec2::new(45.0 * (t * 0.6).cos(), -18.0 * (t * 0.5).sin()),
        80.0,
        Color32::from_rgba_unmultiplied(155, 95, 255, 45),
    );

    // Subtle 3D perspective floor arcs in the hero stage
    for i in 1..=5 {
        let f = i as f32 / 5.0;
        let y = rect.bottom() - 8.0 - (1.0 - f * f) * 44.0;
        let a = (f * 28.0) as u8;
        clip.line_segment(
            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(100, 175, 255, a)),
        );
    }

    let rx = t * 0.42 + tilt_x;
    let ry = t * 0.68 + tilt_y;
    let rz = t * 0.21;

    // 3D Icosahedron vertices & edges
    let phi = (1.0 + 5.0_f32.sqrt()) * 0.5;
    let raw_verts: [[f32; 3]; 12] = [
        [-1.0, phi, 0.0],
        [1.0, phi, 0.0],
        [-1.0, -phi, 0.0],
        [1.0, -phi, 0.0],
        [0.0, -1.0, phi],
        [0.0, 1.0, phi],
        [0.0, -1.0, -phi],
        [0.0, 1.0, -phi],
        [phi, 0.0, -1.0],
        [phi, 0.0, 1.0],
        [-phi, 0.0, -1.0],
        [-phi, 0.0, 1.0],
    ];
    let scale = 42.0_f32;
    let proj_verts: Vec<(Pos2, f32)> = raw_verts
        .iter()
        .map(|&v| {
            let p = rotate_3d([v[0] * scale, v[1] * scale, v[2] * scale], rx, ry, rz);
            project_3d(p, center, 320.0)
        })
        .collect();

    // Collect edges with average depth for back-to-front painter's algorithm
    let mut edges: Vec<(Pos2, Pos2, f32)> = Vec::new();
    for i in 0..12 {
        for j in (i + 1)..12 {
            let a = raw_verts[i];
            let b = raw_verts[j];
            let d2 = (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2);
            if (d2 - 4.0).abs() < 0.25 {
                let (pa, za) = proj_verts[i];
                let (pb, zb) = proj_verts[j];
                edges.push((pa, pb, (za + zb) * 0.5));
            }
        }
    }
    edges.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));

    // Draw back half of crystal + gyro rings
    draw_gyro_ring(&clip, center, 96.0, t * 0.8 + tilt_x, t * 0.5 + tilt_y, ACCENT_CYAN, false);
    draw_gyro_ring(&clip, center, 114.0, -t * 0.55 + tilt_y, t * 0.72 + tilt_x, ACCENT_VIOLET, false);

    for (pa, pb, z) in &edges {
        if *z < 0.0 {
            let depth_t = ((*z + 90.0) / 180.0).clamp(0.0, 1.0);
            let alpha = (35.0 + depth_t * 110.0) as u8;
            clip.line_segment(
                [*pa, *pb],
                Stroke::new(1.1_f32, Color32::from_rgba_unmultiplied(100, 175, 255, alpha)),
            );
        }
    }

    // Center floating 3D medallion holding `sivel.ico`
    let float_y = (t * 2.0).sin() * 3.0;
    let med_center = center + Vec2::new(0.0, float_y);
    let med_r = 34.0;
    // Shadow disc
    clip.circle_filled(
        med_center + Vec2::new(0.0, 5.0),
        med_r + 2.0,
        Color32::from_rgba_unmultiplied(0, 0, 0, 150),
    );
    // Metallic rim
    clip.circle_filled(med_center, med_r, Color32::from_rgb(18, 26, 46));
    clip.circle_stroke(
        med_center,
        med_r,
        Stroke::new(2.0_f32, ACCENT_CYAN),
    );
    clip.circle_stroke(
        med_center,
        med_r + 4.0,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(130, 195, 255, 85)),
    );

    if let Some(tex) = icon_tex {
        let icon_rect = Rect::from_center_size(med_center, Vec2::splat(44.0));
        clip.image(
            tex.id(),
            icon_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }

    // Draw front half of crystal edges + glowing vertices
    for (pa, pb, z) in &edges {
        if *z >= 0.0 {
            let depth_t = ((*z + 90.0) / 180.0).clamp(0.0, 1.0);
            let alpha = (75.0 + depth_t * 165.0) as u8;
            clip.line_segment(
                [*pa, *pb],
                Stroke::new(
                    1.2 + depth_t * 0.9,
                    Color32::from_rgba_unmultiplied(125, 215, 255, alpha),
                ),
            );
        }
    }
    for (p, z) in &proj_verts {
        let depth_t = ((*z + 90.0) / 180.0).clamp(0.0, 1.0);
        let r = 1.6 + depth_t * 2.2;
        let a = (60.0 + depth_t * 190.0) as u8;
        clip.circle_filled(*p, r, Color32::from_rgba_unmultiplied(195, 235, 255, a));
    }

    // Draw front half of gyro rings
    draw_gyro_ring(&clip, center, 96.0, t * 0.8 + tilt_x, t * 0.5 + tilt_y, ACCENT_CYAN, true);
    draw_gyro_ring(&clip, center, 114.0, -t * 0.55 + tilt_y, t * 0.72 + tilt_x, ACCENT_VIOLET, true);

    // Subtle bottom divider line of hero stage
    clip.line_segment(
        [
            Pos2::new(rect.left(), rect.bottom() - 0.5),
            Pos2::new(rect.right(), rect.bottom() - 0.5),
        ],
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(ACCENT_BLUE.r(), ACCENT_BLUE.g(), ACCENT_BLUE.b(), 80)),
    );
}

fn draw_gyro_ring(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    rx: f32,
    ry: f32,
    color: Color32,
    front_half: bool,
) {
    let segs = 48;
    for i in 0..segs {
        let a0 = (i as f32 / segs as f32) * std::f32::consts::TAU;
        let a1 = ((i + 1) as f32 / segs as f32) * std::f32::consts::TAU;
        let p0 = rotate_3d([a0.cos() * radius, a0.sin() * radius * 0.38, a0.sin() * radius * 0.92], rx, ry, 0.0);
        let p1 = rotate_3d([a1.cos() * radius, a1.sin() * radius * 0.38, a1.sin() * radius * 0.92], rx, ry, 0.0);
        let z_mid = (p0[2] + p1[2]) * 0.5;
        if (z_mid >= 0.0) != front_half {
            continue;
        }
        let (s0, _) = project_3d(p0, center, 320.0);
        let (s1, _) = project_3d(p1, center, 320.0);
        let depth_t = ((z_mid + radius) / (2.0 * radius)).clamp(0.0, 1.0);
        let alpha = if front_half {
            (70.0 + depth_t * 140.0) as u8
        } else {
            (20.0 + depth_t * 50.0) as u8
        };
        painter.line_segment(
            [s0, s1],
            Stroke::new(
                if front_half { 1.6_f32 } else { 1.0_f32 },
                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha),
            ),
        );
    }
}

fn rotate_3d(v: [f32; 3], rx: f32, ry: f32, rz: f32) -> [f32; 3] {
    let (sx, cx) = rx.sin_cos();
    let (sy, cy) = ry.sin_cos();
    let (sz, cz) = rz.sin_cos();

    // Rotate X
    let y1 = v[1] * cx - v[2] * sx;
    let z1 = v[1] * sx + v[2] * cx;
    let x1 = v[0];

    // Rotate Y
    let x2 = x1 * cy + z1 * sy;
    let z2 = -x1 * sy + z1 * cy;
    let y2 = y1;

    // Rotate Z
    let x3 = x2 * cz - y2 * sz;
    let y3 = x2 * sz + y2 * cz;
    [x3, y3, z2]
}

fn project_3d(v: [f32; 3], center: Pos2, fov: f32) -> (Pos2, f32) {
    let persp = fov / (fov - v[2]).max(40.0);
    (Pos2::new(center.x + v[0] * persp, center.y + v[1] * persp), v[2])
}
