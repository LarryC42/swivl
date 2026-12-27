//! About Swivl: a live 3D hero, who made it, and rolling credits for every
//! open-source package it stands on (each one opens its full license).
use super::controls::{glass_button, tip};
use crate::ui::theme::*;
use egui::{
    pos2, vec2, Align2, Color32, Context, Key, Order, Pos2, Rect, RichText, Sense, Stroke,
    TextureHandle, TextureOptions, Ui, Vec2,
};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const AUTHOR: &str = "Larry Charlton";

pub struct AboutModalState {
    pub open: bool,
    icon_tex: Option<TextureHandle>,
    copied_until: f64,
    credits: Option<Credits>,
}

impl AboutModalState {
    pub fn new() -> Self {
        Self {
            open: false,
            icon_tex: None,
            copied_until: 0.0,
            credits: None,
        }
    }

    pub fn toggle(&mut self) {
        self.credits = None;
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

        // The hero and the credit roll are always in motion.
        ctx.request_repaint_after(std::time::Duration::from_millis(16));

        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            // Step back one level: license -> credits -> about -> closed.
            match &mut self.credits {
                Some(credits) if credits.reading.is_some() => credits.reading = None,
                Some(_) => self.credits = None,
                None => self.open = false,
            }
            return;
        }

        if self.icon_tex.is_none() {
            let bytes = include_bytes!("../../swivl.ico");
            if let Ok(img) = image::load_from_memory(bytes) {
                let rgba = img.into_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                let color_img = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                self.icon_tex = Some(ctx.load_texture(
                    "about_sivel_icon_hd",
                    color_img,
                    TextureOptions::LINEAR,
                ));
            }
        }

        let screen = ctx.screen_rect();
        let time = ctx.input(|i| i.time);

        egui::Area::new(egui::Id::new("swivl_about_scrim"))
            .order(Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter()
                    .rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(3, 5, 10, 200));
                if resp.clicked() {
                    self.open = false;
                }
            });

        let modal_w = 560.0_f32.min(screen.width() - 32.0);
        let mut close_clicked = false;

        egui::Area::new(egui::Id::new("swivl_about_card"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                panel_frame(accent_cyan()).show(ui, |ui| {
                    ui.set_width(modal_w);
                    ui.spacing_mut().item_spacing = vec2(8., 0.);

                    if let Some(credits) = &mut self.credits {
                        if credits.show(ui, screen.height()) {
                            self.credits = None;
                        }
                        return;
                    }

                    let hero_h = (screen.height() - 400.).clamp(130., 200.);
                    let (hero_rect, hero_resp) =
                        ui.allocate_exact_size(vec2(modal_w, hero_h), Sense::hover());
                    // Keep the stage inside the pane's rounded shoulders.
                    let stage = ui.painter().with_clip_rect(hero_rect.shrink2(vec2(1., 0.)));
                    paint_3d_hero_stage(
                        &stage,
                        hero_rect.translate(vec2(0., 1.)),
                        time,
                        hero_resp.hover_pos(),
                        self.icon_tex.as_ref(),
                    );
                    paint_vertical_gradient(
                        &stage,
                        Rect::from_min_max(
                            pos2(hero_rect.left(), hero_rect.bottom() - 46.),
                            hero_rect.max,
                        ),
                        Color32::TRANSPARENT,
                        rgb(13, 17, 28),
                    );

                    egui::Frame::new()
                        .inner_margin(egui::Margin {
                            left: 26,
                            right: 26,
                            top: 2,
                            bottom: 22,
                        })
                        .show(ui, |ui| {
                            // Name, version and what it is.
                            let (row, _) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 40.),
                                Sense::hover(),
                            );
                            let name = line(ui, "Swivl", font_bold(30.), Color32::WHITE, 200.);
                            let name_w = name.size().x;
                            ui.painter().galley(
                                pos2(row.left(), row.center().y - name.size().y * 0.5),
                                name,
                                Color32::WHITE,
                            );
                            let mut x = row.left() + name_w + 14.;
                            let cy = row.center().y + 4.;
                            x += paint_chip(ui, pos2(x, cy), &format!("v{VERSION}"), accent_cyan(), 1.)
                                + 6.;
                            paint_chip(ui, pos2(x, cy), "RUST  ·  EGUI", accent_violet(), 1.);

                            ui.add_space(2.);
                            ui.label(
                                RichText::new(
                                    "Launch apps, switch windows and manage virtual desktops.",
                                )
                                .font(font(13.5))
                                .color(INK_DIM),
                            );
                            ui.add_space(8.);
                            let (row, _) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 22.),
                                Sense::hover(),
                            );
                            let by = line(ui, "Created by", font(13.), INK_DIM, 120.);
                            let who = line(ui, AUTHOR, font_bold(14.), INK, 240.);
                            let with = line(ui, "with AI assistance", font(13.), INK_DIM, 200.);
                            let mut x = row.left();
                            for (galley, nudge) in [(by, 0.), (who, -0.5), (with, 0.)] {
                                let w = galley.size().x;
                                ui.painter().galley(
                                    pos2(x, row.center().y - galley.size().y * 0.5 + nudge),
                                    galley,
                                    INK,
                                );
                                x += w + 6.;
                            }

                            ui.add_space(16.);
                            let (row, _) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 70.),
                                Sense::hover(),
                            );
                            let stats = [
                                (available_count, "apps, tools and places", accent_cyan()),
                                (running_count, "open windows", accent_violet()),
                                (desktop_count, "virtual desktops", ACCENT_GOLD),
                            ];
                            let w = (row.width() - 20.) / 3.;
                            for (i, (value, label, accent)) in stats.into_iter().enumerate() {
                                let rect = Rect::from_min_size(
                                    pos2(row.left() + i as f32 * (w + 10.), row.top()),
                                    vec2(w, 66.),
                                );
                                stat_slab(ui, rect, value, label, accent);
                            }

                            ui.add_space(16.);
                            key_legend(
                                ui,
                                &[
                                    (&["Ctrl", "Win"], "Summon"),
                                    (&["Tab"], "Switch view"),
                                    (&["↑", "↓"], "Navigate"),
                                    (&["Enter"], "Open or switch"),
                                    (&["Ctrl", "P"], "Pin"),
                                    (&["F2"], "Alias or rename"),
                                    (&["Ctrl", "Del"], "Delete or close"),
                                    (&["Ctrl", "H"], "Hide app"),
                (&["Ctrl", "Shift", "H"], "Hidden apps"),
                (&["F4"], "Card menu"),
                (&["Ctrl", ","], "Settings"),
                (&["F5"], "Scan or refresh"),
                (&["F12"], "Power"),
                                ],
                            );

                            ui.add_space(18.);
                            ui.horizontal(|ui| {
                                let credits = glass_button(ui, "Credits & licenses", 158., accent_cyan());
                                tip(&credits, "Roll the credits", "Ctrl+L");
                                if credits.clicked()
                                    || ui.input(|i| i.modifiers.ctrl && i.key_pressed(Key::L))
                                {
                                    self.credits = Some(Credits::default());
                                }
                                let copied = time < self.copied_until;
                                let copy = glass_button(
                                    ui,
                                    if copied { "Copied" } else { "Copy diagnostics" },
                                    142.,
                                    if copied { ACCENT_GREEN } else { INK_FAINT },
                                );
                                tip(&copy, "Copy diagnostics", "Ctrl+D");
                                if copy.clicked()
                                    || ui.input(|i| i.modifiers.ctrl && i.key_pressed(Key::D))
                                {
                                    ctx.copy_text(format!(
                                        "Swivl v{VERSION} | OS: Windows (Native Win32) | Indexed: {available_count} | Running: {running_count} | Virtual Desktops: {desktop_count}"
                                    ));
                                    self.copied_until = time + 2.2;
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let close = glass_button(ui, "Close", 92., accent_blue());
                                        tip(&close, "Close About", "Esc");
                                        close_clicked = close.clicked();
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

/// One live number on its own tinted slab.
fn stat_slab(ui: &Ui, rect: Rect, value: usize, label: &str, accent: Color32) {
    let mut slab = Slab::new(rect, 13., mix(rgb(22, 28, 44), accent, 0.08));
    slab.wash = Some((rect.left_bottom(), rect.width() * 0.9, fade(accent, 0.42)));
    slab.rim_top = mix(Color32::from_white_alpha(56), accent, 0.5);
    slab.rim_bottom = fade(accent, 0.35);
    slab.edge = mix(rgb(5, 7, 13), accent, 0.2);
    slab.thickness = 3.;
    paint_slab(ui.painter(), &slab);
    ui.painter().text(
        rect.left_top() + vec2(14., 24.),
        Align2::LEFT_CENTER,
        value.to_string(),
        font_bold(24.),
        Color32::WHITE,
    );
    ui.painter().text(
        rect.left_top() + vec2(14., 48.),
        Align2::LEFT_CENTER,
        label,
        font(11.5),
        mix(INK_DIM, accent, 0.25),
    );
}

/// Keycaps and their meanings, flowing onto as many rows as they need.
fn key_legend(ui: &mut Ui, items: &[(&[&str], &str)]) {
    let width = ui.available_width();
    let measure = |ui: &Ui, keys: &[&str], label: &str| {
        let keys_w: f32 = keys
            .iter()
            .map(|k| (line(ui, k, font_bold(11.), INK, 80.).size().x + 12.).max(22.) + 3.)
            .sum();
        keys_w + 4. + line(ui, label, font(12.), INK_DIM, 160.).size().x + 18.
    };
    let mut rows = 1;
    let mut x = 0.;
    for (keys, label) in items {
        let w = measure(ui, keys, label);
        if x + w - 18. > width {
            rows += 1;
            x = 0.;
        }
        x += w;
    }
    let (rect, _) = ui.allocate_exact_size(vec2(width, rows as f32 * 28. - 6.), Sense::hover());
    let (mut x, mut cy) = (rect.left(), rect.top() + 11.);
    for (keys, label) in items {
        if x + measure(ui, keys, label) - 18. > rect.right() {
            x = rect.left();
            cy += 28.;
        }
        for key in *keys {
            x += paint_keycap(ui, pos2(x, cy), key, 1.) + 3.;
        }
        let label = line(ui, label, font(12.), INK_DIM, 160.);
        let w = label.size().x;
        ui.painter().galley(
            pos2(x + 4., cy - label.size().y * 0.5 - 0.5),
            label,
            INK_DIM,
        );
        x += 4. + w + 18.;
    }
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
    paint_vertical_gradient(&clip, rect, rgb(13, 21, 44), rgb(14, 18, 30));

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
    let scale = 42.0_f32.min(rect.height() * 0.21);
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
    draw_gyro_ring(
        &clip,
        center,
        scale * 2.05,
        t * 0.8 + tilt_x,
        t * 0.5 + tilt_y,
        accent_cyan(),
        false,
    );
    draw_gyro_ring(
        &clip,
        center,
        scale * 2.35,
        -t * 0.55 + tilt_y,
        t * 0.72 + tilt_x,
        accent_violet(),
        false,
    );

    for (pa, pb, z) in &edges {
        if *z < 0.0 {
            let depth_t = ((*z + 90.0) / 180.0).clamp(0.0, 1.0);
            let alpha = (35.0 + depth_t * 110.0) as u8;
            clip.line_segment(
                [*pa, *pb],
                Stroke::new(
                    1.1_f32,
                    Color32::from_rgba_unmultiplied(100, 175, 255, alpha),
                ),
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
    clip.circle_filled(med_center, med_r, rgb(18, 26, 46));
    clip.circle_stroke(med_center, med_r, Stroke::new(2.0_f32, accent_cyan()));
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
    draw_gyro_ring(
        &clip,
        center,
        scale * 2.05,
        t * 0.8 + tilt_x,
        t * 0.5 + tilt_y,
        accent_cyan(),
        true,
    );
    draw_gyro_ring(
        &clip,
        center,
        scale * 2.35,
        -t * 0.55 + tilt_y,
        t * 0.72 + tilt_x,
        accent_violet(),
        true,
    );

    // Subtle bottom divider line of hero stage
    clip.line_segment(
        [
            Pos2::new(rect.left(), rect.bottom() - 0.5),
            Pos2::new(rect.right(), rect.bottom() - 0.5),
        ],
        Stroke::new(
            1.0_f32,
            Color32::from_rgba_unmultiplied(
                accent_blue().r(),
                accent_blue().g(),
                accent_blue().b(),
                80,
            ),
        ),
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
        let p0 = rotate_3d(
            [
                a0.cos() * radius,
                a0.sin() * radius * 0.38,
                a0.sin() * radius * 0.92,
            ],
            rx,
            ry,
            0.0,
        );
        let p1 = rotate_3d(
            [
                a1.cos() * radius,
                a1.sin() * radius * 0.38,
                a1.sin() * radius * 0.92,
            ],
            rx,
            ry,
            0.0,
        );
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
    (
        Pos2::new(center.x + v[0] * persp, center.y + v[1] * persp),
        v[2],
    )
}

type Package = (String, String, String, Vec<usize>);
type Notices = (Vec<Package>, Vec<String>);

fn notices() -> &'static Notices {
    static DATA: std::sync::OnceLock<Notices> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("notices.json")).expect("embedded license data")
    })
}

const COLUMNS: usize = 3;
/// Points per second the credits climb.
const ROLL_SPEED: f32 = 36.;

enum CreditLine {
    Gap(f32),
    /// Small spaced capitals introducing a section.
    Role(&'static str),
    Title(String),
    Name(String),
    Note(String),
    /// A row of packages, by index into the notices.
    Packages(Vec<usize>),
}

impl CreditLine {
    fn height(&self) -> f32 {
        match self {
            Self::Gap(h) => *h,
            Self::Role(_) => 24.,
            Self::Title(_) => 52.,
            Self::Name(_) => 34.,
            Self::Note(_) => 22.,
            Self::Packages(_) => 26.,
        }
    }
}

/// The roll, top to bottom: the maker first, then everything Swivl is built on.
fn credit_lines() -> &'static [CreditLine] {
    static LINES: std::sync::OnceLock<Vec<CreditLine>> = std::sync::OnceLock::new();
    LINES.get_or_init(|| {
        use CreditLine::*;
        let packages = &notices().0;
        let mut lines = vec![
            Title("Swivl".into()),
            Note(format!("version {VERSION}")),
            Gap(54.),
            Role("CREATED BY"),
            Name(AUTHOR.into()),
            Gap(26.),
            Role("WITH"),
            Name("AI assistance".into()),
            Note("design and code written in collaboration with AI".into()),
            Gap(54.),
            Role("BUILT WITH"),
            Name("Rust".into()),
            Name("egui  ·  eframe".into()),
            Name("windows-rs".into()),
            Gap(54.),
            Role("STANDING ON THE SHOULDERS OF"),
            Name(format!("{} open-source packages", packages.len())),
            Note("select any of them to read its license".into()),
            Gap(22.),
        ];
        let indices: Vec<usize> = (0..packages.len()).collect();
        lines.extend(indices.chunks(COLUMNS).map(|row| Packages(row.to_vec())));
        lines.extend([
            Gap(64.),
            Role("THANK YOU"),
            Name("to everyone who shares their work".into()),
            Gap(40.),
        ]);
        lines
    })
}

#[derive(Default)]
struct Credits {
    /// How far the roll has climbed; `None` until the first frame sizes it.
    offset: Option<f32>,
    paused: bool,
    reading: Option<usize>,
}

impl Credits {
    /// Returns true when the user asks to go back to About.
    fn show(&mut self, ui: &mut Ui, screen_height: f32) -> bool {
        let height = (screen_height - 170.).clamp(280., 520.);
        let mut back = false;
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(22, 18))
            .show(ui, |ui| {
                let (bar, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::hover());
                let back_rect = Rect::from_min_size(bar.min, vec2(74., 36.));
                let mut bar_ui = ui.new_child(egui::UiBuilder::new().max_rect(back_rect));
                let button = glass_button(&mut bar_ui, "Back", 74., INK_FAINT);
                tip(&button, "Back", "Esc");
                if button.clicked() {
                    match self.reading.take() {
                        Some(_) => {}
                        None => back = true,
                    }
                }
                match self.reading {
                    Some(index) => self.show_license(ui, bar, index, height),
                    None => self.show_roll(ui, bar, height),
                }
            });
        back
    }

    fn show_roll(&mut self, ui: &mut Ui, bar: Rect, height: f32) {
        ui.painter().text(
            bar.center(),
            Align2::CENTER_CENTER,
            "Credits",
            font_bold(16.),
            INK,
        );
        let hint = line(
            ui,
            if self.paused { "resume" } else { "pause" },
            font(11.5),
            INK_DIM,
            80.,
        );
        let hint_x = bar.right() - hint.size().x;
        ui.painter().galley(
            pos2(hint_x, bar.center().y - hint.size().y * 0.5 - 0.5),
            hint,
            INK_DIM,
        );
        paint_keycap(ui, pos2(hint_x - 52., bar.center().y), "Space", 1.);

        ui.add_space(10.);
        let (view, drag) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click_and_drag());
        let p = ui.painter().with_clip_rect(view);
        paint_ellipse_glow(
            &p,
            view.center(),
            vec2(view.width() * 0.6, view.height() * 0.55),
            fade(accent_blue(), 0.1),
        );

        let lines = credit_lines();
        let total: f32 = lines.iter().map(CreditLine::height).sum();
        let offset = self.offset.get_or_insert(-view.height() * 0.62);
        if ui.input(|i| i.key_pressed(Key::Space)) {
            self.paused = !self.paused;
        }
        let wheel = if ui.rect_contains_pointer(view) {
            ui.input(|i| i.smooth_scroll_delta.y)
        } else {
            0.
        };
        let step = ui.input(|i| i.key_down(Key::ArrowDown) as i32 - i.key_down(Key::ArrowUp) as i32)
            as f32;
        let dt = ui.input(|i| i.stable_dt).min(0.05);
        *offset -= wheel + drag.drag_delta().y - step * dt * 420.;

        let packages = &notices().0;
        let column = view.width() / COLUMNS as f32;
        let mut hovering = false;
        let mut y = view.top() - *offset;
        for entry in lines {
            let h = entry.height();
            let cy = y + h * 0.5;
            y += h;
            if cy < view.top() - 30. || cy > view.bottom() + 30. {
                continue;
            }
            // Lines surface from the dark and sink back into it.
            let alpha = ((cy - view.top()) / 64.).clamp(0., 1.)
                * ((view.bottom() - cy) / 84.).clamp(0., 1.);
            let center = pos2(view.center().x, cy);
            let text = |s: &str, f: egui::FontId, c: Color32| {
                p.text(center, Align2::CENTER_CENTER, s, f, fade(c, alpha));
            };
            match entry {
                CreditLine::Gap(_) => {}
                CreditLine::Role(s) => {
                    // Letter-spaced capitals, set by hand.
                    let spaced: String = s.chars().flat_map(|c| [c, '\u{2009}']).collect();
                    text(&spaced, font_bold(10.5), accent_cyan());
                }
                CreditLine::Title(s) => {
                    paint_ellipse_glow(
                        &p,
                        center,
                        vec2(150., 44.),
                        fade(accent_cyan(), 0.2 * alpha),
                    );
                    text(s, font_bold(40.), Color32::WHITE);
                }
                CreditLine::Name(s) => text(s, font_bold(21.), INK),
                CreditLine::Note(s) => text(s, font(12.5), INK_DIM),
                CreditLine::Packages(row) => {
                    for (slot, &index) in row.iter().enumerate() {
                        let cell = Rect::from_min_size(
                            pos2(view.left() + slot as f32 * column, cy - h * 0.5),
                            vec2(column, h),
                        );
                        let live = alpha > 0.6 && !drag.dragged();
                        let resp = ui.interact(
                            cell.intersect(view),
                            ui.id().with(("credit", index)),
                            if live { Sense::click() } else { Sense::hover() },
                        );
                        let hot = live && resp.hovered();
                        hovering |= hot;
                        let (name, _, license, _) = &packages[index];
                        if hot {
                            p.rect_filled(
                                cell.shrink2(vec2(4., 2.)),
                                8.,
                                fade(accent_cyan(), 0.14),
                            );
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        let mut job = egui::text::LayoutJob::default();
                        job.append(
                            name,
                            0.,
                            egui::TextFormat::simple(
                                font_bold(12.5),
                                fade(if hot { Color32::WHITE } else { INK }, alpha),
                            ),
                        );
                        job.append(
                            license.split([' ', '/']).next().unwrap_or_default(),
                            7.,
                            egui::TextFormat::simple(font(10.5), fade(INK_FAINT, alpha)),
                        );
                        job.wrap = egui::text::TextWrapping {
                            max_width: column - 16.,
                            max_rows: 1,
                            break_anywhere: true,
                            overflow_character: Some('…'),
                        };
                        let galley = ui.fonts(|f| f.layout_job(job));
                        p.galley(cell.center() - galley.size() * 0.5, galley, INK);
                        if resp.clicked() {
                            self.reading = Some(index);
                        }
                    }
                }
            }
        }

        // Roll on unless the viewer is reading, scrubbing or has paused it.
        let offset = self.offset.get_or_insert(0.);
        if !self.paused && !hovering && !drag.dragged() && wheel == 0. {
            *offset += dt * ROLL_SPEED;
        }
        // When the last line has left, start again from below the stage.
        if *offset > total {
            *offset = -view.height();
        }
        *offset = offset.max(-view.height());
    }

    fn show_license(&mut self, ui: &mut Ui, bar: Rect, index: usize, height: f32) {
        let (packages, texts) = notices();
        let (name, version, license, ids) = &packages[index];
        let title = line(ui, name, font_bold(17.), Color32::WHITE, bar.width() * 0.45);
        let title_w = title.size().x;
        let x = bar.left() + 90.;
        ui.painter().galley(
            pos2(x, bar.center().y - title.size().y * 0.5 - 0.5),
            title,
            INK,
        );
        let ver = line(ui, version, font(12.5), INK_DIM, 120.);
        let ver_w = ver.size().x;
        ui.painter().galley(
            pos2(x + title_w + 8., bar.center().y - ver.size().y * 0.5 + 1.),
            ver,
            INK_DIM,
        );
        paint_chip(
            ui,
            pos2(x + title_w + ver_w + 20., bar.center().y + 1.),
            license,
            accent_cyan(),
            1.,
        );

        ui.add_space(12.);
        egui::Frame::new()
            .fill(rgb(6, 8, 15))
            .stroke(Stroke::new(1.0_f32, Color32::from_white_alpha(20)))
            .corner_radius(12)
            .inner_margin(egui::Margin::symmetric(16, 12))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt(("license", index))
                    .max_height(height - 26.)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 14.;
                        for id in ids {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&texts[*id]).font(font(12.)).color(INK_DIM),
                                )
                                .wrap()
                                .selectable(true),
                            );
                        }
                    });
            });
    }
}

#[test]
fn embedded_licenses_resolve() {
    let (packages, texts) = notices();
    assert!(packages.iter().any(|p| p.0 == "egui"));
    for (name, _, _, ids) in packages {
        assert!(
            !ids.is_empty() && ids.iter().all(|i| !texts[*i].is_empty()),
            "{name}"
        );
    }
}

#[test]
fn credits_name_the_author_before_every_package() {
    let lines = credit_lines();
    let author = lines
        .iter()
        .position(|l| matches!(l, CreditLine::Name(n) if n == AUTHOR))
        .expect("author credited");
    let ai = lines
        .iter()
        .position(|l| matches!(l, CreditLine::Name(n) if n.contains("AI")))
        .expect("AI assistance credited");
    let first_package = lines
        .iter()
        .position(|l| matches!(l, CreditLine::Packages(_)))
        .unwrap();
    assert!(author < ai && ai < first_package);
    let listed: usize = lines
        .iter()
        .map(|l| match l {
            CreditLine::Packages(row) => row.len(),
            _ => 0,
        })
        .sum();
    assert_eq!(listed, notices().0.len());
}
