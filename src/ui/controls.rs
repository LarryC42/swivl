use super::symbols::{paint_close_icon, paint_power_icon};
use super::theme::*;
use egui::{
    vec2, Color32, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, ViewportCommand,
};

static TIPS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Turn the hover tooltips on or off everywhere.
pub fn set_tips(on: bool) {
    TIPS.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn tip(response: &Response, description: &str, shortcut: &str) {
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, response.enabled(), description)
    });
    if !TIPS.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    response.clone().on_hover_ui_at_pointer(|ui| {
        ui.horizontal(|ui| {
            ui.add_space(2.);
            ui.label(RichText::new(description).font(font(13.)).color(INK));
            ui.add_space(4.);
            let (r, _) = ui.allocate_exact_size(vec2(0., 22.), Sense::hover());
            let w = paint_keycap(ui, r.left_center(), shortcut, 1.);
            ui.add_space(w + 2.);
        });
    });
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    /// The settings panel.
    Menu,
    /// Close a panel.
    Shut,
    /// Launch an app.
    Open,
    /// Bring a window to the front.
    Switch,
    Apps,
    Windows,
    Info,
    Scan,
    Reset,
    Power,
    Min,
    Max,
    Restore,
    Close,
    Dismiss,
    Remove,
    Pin,
    Unpin,
    Edit,
    EditItem,
    Alias,
    /// Hide an app from the Apps list.
    Hide,
    /// Put a hidden app back.
    Unhide,
    /// Browse hidden apps.
    Hidden,
    /// Keep a suggested app visible.
    Keep,
    /// Hand something to another program.
    Send,
}

impl Icon {
    /// Label, shortcut and accent colour.
    pub fn details(self) -> (&'static str, &'static str, Color32) {
        match self {
            Self::Send => ("Send to…", "Ctrl+S", accent_cyan()),
            Self::Menu => ("Settings", "Ctrl+,", accent_cyan()),
            Self::Shut => ("Close", "Esc", INK_DIM),
            Self::Open => ("Open", "Enter", accent_cyan()),
            Self::Switch => ("Switch", "Enter", accent_cyan()),
            Self::Apps => ("Available apps", "Ctrl+1", accent_cyan()),
            Self::Windows => ("Running windows", "Ctrl+2", accent_violet()),
            Self::Info => ("About Swivl and licenses", "F1", accent_cyan()),
            Self::Scan => ("Scan for apps", "Ctrl+R", accent_cyan()),
            Self::Reset => ("Clear All / Reset", "Ctrl+Shift+R", ACCENT_RED),
            Self::Power => ("Power and session", "F12", ACCENT_RED),
            Self::Min => ("Minimize Swivl", "Ctrl+M", INK_DIM),
            Self::Max => ("Maximize Swivl", "F11", INK_DIM),
            Self::Restore => ("Restore window size", "F11", INK_DIM),
            Self::Close => ("Hide in system tray", "Alt+F4", ACCENT_RED),
            Self::Dismiss => ("Close window", "Ctrl+Del", ACCENT_RED),
            Self::Remove => ("Delete item", "Ctrl+Del", ACCENT_RED),
            Self::Pin => ("Pin app", "Ctrl+P", ACCENT_GOLD),
            Self::Unpin => ("Unpin app", "Ctrl+P", ACCENT_GOLD),
            Self::Edit => ("Rename window", "F2", accent_violet()),
            Self::EditItem => ("Edit item", "Ctrl+E", accent_violet()),
            Self::Alias => ("Edit launch aliases", "F2", accent_cyan()),
            Self::Hide => ("Hide this app", "Ctrl+H", INK_DIM),
            Self::Unhide => ("Restore to Apps", "Enter", ACCENT_GREEN),
            Self::Hidden => ("Hidden apps", "Ctrl+Shift+H", INK_DIM),
            Self::Keep => ("Keep this app visible", "Ctrl+K", ACCENT_GREEN),
        }
    }
    /// One line on what the action does, for the menu around a card.
    pub fn blurb(self) -> &'static str {
        match self {
            Self::Open => "Launch it and step aside",
            Self::Switch => "Bring this window to the front",
            Self::Pin => "Keep it at the top of the list",
            Self::Unpin => "Let it fall back into the list",
            Self::EditItem => "Change its name, note or arguments",
            Self::Alias => "Add extra names to find it by",
            Self::Hide => "Tuck it away; restore it any time",
            Self::Unhide => "Put it back in the Apps list",
            Self::Keep => "Leave it and stop suggesting it",
            Self::Remove => "Take it off Swivl's list",
            Self::Edit => "Give this window your own label",
            Self::Dismiss => "Ask this window to close",
            Self::Send => "Hand it or its icon to another program",
            _ => "",
        }
    }
    fn draw(self, p: &egui::Painter, c: egui::Pos2, color: Color32) {
        self.draw_scaled(p, c, color, 0.9);
    }
    pub fn draw_scaled(self, p: &egui::Painter, c: egui::Pos2, color: Color32, k: f32) {
        let s = Stroke::new(1.6_f32, color);
        let vec2 = |x: f32, y: f32| egui::vec2(x * k, y * k);
        let line = |a, b| {
            p.line_segment([c + a, c + b], s);
        };
        let box_at = |x, y, w, h| {
            p.rect_stroke(
                Rect::from_center_size(c + vec2(x, y), vec2(w, h)),
                2.,
                s,
                StrokeKind::Middle,
            );
        };
        match self {
            Self::Menu => {
                for y in [-5.5, 0., 5.5] {
                    line(vec2(-8., y), vec2(8., y));
                }
            }
            Self::Open | Self::Switch => {
                line(vec2(-8., 0.), vec2(8., 0.));
                line(vec2(2., -6.), vec2(8., 0.));
                line(vec2(2., 6.), vec2(8., 0.));
            }
            Self::Send => {
                // An arrow leaving a tray.
                line(vec2(0., 4.), vec2(0., -8.));
                line(vec2(-4.5, -3.5), vec2(0., -8.));
                line(vec2(4.5, -3.5), vec2(0., -8.));
                line(vec2(-8., 1.), vec2(-8., 8.));
                line(vec2(-8., 8.), vec2(8., 8.));
                line(vec2(8., 8.), vec2(8., 1.));
            }
            Self::Apps => {
                for x in [-5., 5.] {
                    for y in [-5., 5.] {
                        p.rect_filled(
                            Rect::from_center_size(c + vec2(x, y), vec2(7.5, 7.5)),
                            2.,
                            color,
                        );
                    }
                }
            }
            Self::Windows => {
                box_at(-2., 2., 15., 12.);
                line(vec2(-5., -8.), vec2(9., -8.));
                line(vec2(9., -8.), vec2(9., 4.));
            }
            Self::Scan => {
                crate::ui::symbols::paint_restart_icon(p, c, 22. * k, color);
            }
            Self::Reset | Self::Remove => {
                // Hand-drawn trash/clear symbol
                line(vec2(-7., -5.), vec2(7., -5.));
                line(vec2(-3., -8.), vec2(3., -8.));
                box_at(0., 2., 10., 12.);
                line(vec2(-2., -1.), vec2(-2., 5.));
                line(vec2(2., -1.), vec2(2., 5.));
            }
            Self::Info => {
                p.circle_stroke(c, 9. * k, s);
                p.circle_filled(c - vec2(0., 4.), 1.3 * k, color);
                line(vec2(0., 0.), vec2(0., 5.));
            }
            Self::Power => paint_power_icon(p, c, 22. * k, color),
            Self::Min => line(vec2(-6., 0.), vec2(6., 0.)),
            Self::Max => box_at(0., 0., 13., 13.),
            Self::Restore => {
                box_at(-2., 2., 11., 11.);
                line(vec2(-4., -7.), vec2(7., -7.));
                line(vec2(7., -7.), vec2(7., 4.));
            }
            Self::Close | Self::Dismiss | Self::Shut => paint_close_icon(p, c, 17. * k, color),
            Self::Pin | Self::Unpin => {
                let pts = [
                    (-4., -9.),
                    (4., -9.),
                    (4., -7.),
                    (3., -7.),
                    (3., -1.),
                    (6., 2.),
                    (-6., 2.),
                    (-3., -1.),
                    (-3., -7.),
                    (-4., -7.),
                    (-4., -9.),
                ];
                let rot = |x: f32, y: f32| c + vec2(0.8 * x - 0.6 * y - 1., 0.6 * x + 0.8 * y - 1.);
                if matches!(self, Self::Unpin) {
                    p.add(egui::Shape::convex_polygon(
                        vec![rot(-3., -8.), rot(3., -8.), rot(3., 2.), rot(-3., 2.)],
                        color,
                        Stroke::NONE,
                    ));
                }
                p.add(egui::Shape::line(pts.map(|(x, y)| rot(x, y)).to_vec(), s));
                p.line_segment([rot(0., 2.), rot(0., 10.)], s);
            }
            Self::Edit | Self::EditItem => {
                p.add(egui::Shape::closed_line(
                    [(-8., 8.), (-7., 3.), (4., -8.), (8., -4.), (-3., 7.)]
                        .map(|(x, y)| c + vec2(x, y))
                        .to_vec(),
                    s,
                ));
                line(vec2(1., -5.), vec2(5., -1.));
                line(vec2(1., 8.), vec2(8., 8.));
            }
            Self::Hide | Self::Unhide | Self::Hidden | Self::Keep => {
                // An eye: two lids meeting at the corners, and a pupil.
                let lid = |sign: f32| {
                    (0..=12)
                        .map(|i| {
                            let u = i as f32 / 12. * 2. - 1.;
                            c + vec2(u * 9., sign * 5.2 * (1. - u * u))
                        })
                        .collect::<Vec<_>>()
                };
                p.add(egui::Shape::line(lid(-1.), s));
                p.add(egui::Shape::line(lid(1.), s));
                p.circle_filled(c, 2.4 * k, color);
                if !matches!(self, Self::Unhide | Self::Keep) {
                    line(vec2(-7., 7.), vec2(7., -7.));
                }
            }
            Self::Alias => {
                p.add(egui::Shape::closed_line(
                    [(-8., -8.), (0., -8.), (9., 1.), (1., 9.), (-8., 0.)]
                        .map(|(x, y)| c + vec2(x, y))
                        .to_vec(),
                    s,
                ));
                p.circle_filled(c - vec2(4., 4.), 1.6 * k, color);
            }
        }
    }
}

pub fn button(ui: &mut Ui, icon: Icon) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(36., 36.), Sense::hover());
    icon_button_at(ui, rect, icon, 1.)
}

/// A glass key with an engraved glyph. `opacity` lets cards fade their
/// actions in; a faded button cannot be pressed.
pub fn icon_button_at(ui: &mut Ui, rect: Rect, icon: Icon, opacity: f32) -> bool {
    icon_button_lit(ui, rect, icon, opacity, 0.)
}

/// As [`icon_button_at`]; `lit` from 0 to 1 lights the key in its accent,
/// for a key that stands for something currently open.
pub fn icon_button_lit(ui: &mut Ui, rect: Rect, icon: Icon, opacity: f32, lit: f32) -> bool {
    let (label, key, accent) = icon.details();
    let caption = matches!(icon, Icon::Min | Icon::Max | Icon::Restore | Icon::Close);
    let live = opacity > 0.5;
    let response = ui.interact(
        rect,
        ui.id()
            .with(("icon_button", rect.min.x as i32, rect.min.y as i32)),
        if live { Sense::click() } else { Sense::hover() },
    );
    let hover = response.hovered() && live;
    let down = response.is_pointer_button_down_on();
    let lift = ui
        .ctx()
        .animate_bool_with_time(response.id.with("rise"), hover, 0.1);
    let glow = lift.max(lit);
    let p = ui.painter();
    if caption {
        // Window controls stay flat until touched.
        if lift > 0. {
            p.rect_filled(rect.shrink(2.), 9., fade(accent, 0.22 * lift));
        }
        icon.draw(p, rect.center(), mix(INK_DIM, Color32::WHITE, lift));
    } else {
        let face = rect.translate(vec2(0., if down { 1.5 } else { -1.5 * lift }));
        let mut slab = Slab::new(
            face,
            11.,
            fade(
                mix(rgb(30, 38, 58), accent, 0.1 + 0.22 * lift + 0.3 * lit),
                opacity,
            ),
        );
        slab.rim_top = fade(
            mix(Color32::from_white_alpha(60), accent, 0.5 * glow),
            opacity,
        );
        slab.rim_bottom = fade(accent, (0.1 + 0.3 * glow) * opacity);
        slab.edge = fade(rgb(6, 9, 17), opacity);
        slab.thickness = if down { 1. } else { 3. + lift };
        slab.shadow = (8. + 6. * lift, 3. + 2. * lift, 0.35 * opacity);
        slab.glow = (glow > 0.01).then(|| fade(accent, (0.28 * lift + 0.4 * lit) * opacity));
        paint_slab(p, &slab);
        icon.draw(
            p,
            face.center(),
            fade(mix(mix(accent, INK, 0.45), Color32::WHITE, glow), opacity),
        );
    }
    if live {
        tip(&response, label, key);
    }
    response.clicked()
}

/// Apps / Windows switch: one recessed track with a glowing thumb that
/// slides between the two views.
/// Replaces the Apps / Windows switch while the hidden list is showing: one
/// amber badge that names the view and leads back to Apps when clicked.
/// The header's badge for a side list (hidden apps, a folder's programs):
/// what it is, how many, and the way back to Apps.
pub fn hidden_badge(ui: &mut Ui, icon: Icon, label: &str, count: usize, accent: Color32) -> bool {
    let seg = vec2(258., 42.);
    let (track, _) = ui.allocate_exact_size(seg, Sense::hover());
    let response = ui.interact(track, ui.id().with("hidden_badge"), Sense::click());
    let hot = response.hovered();
    let mut slab = Slab::new(track.shrink(2.), 14., mix(rgb(40, 32, 18), accent, 0.22));
    slab.top = mix(rgb(46, 36, 20), accent, if hot { 0.34 } else { 0.24 });
    slab.bottom = mix(rgb(22, 18, 12), accent, 0.1);
    slab.rim_top = mix(Color32::from_white_alpha(110), accent, 0.5);
    slab.rim_bottom = fade(accent, 0.6);
    slab.thickness = 3.;
    slab.glow = Some(fade(accent, if hot { 0.4 } else { 0.28 }));
    slab.wash = Some((track.center_bottom(), seg.x * 0.6, fade(accent, 0.4)));
    paint_slab(ui.painter(), &slab);

    let ink = mix(accent, Color32::WHITE, 0.7);
    let p = ui.painter();
    let scale = ui.ctx().pixels_per_point();
    let snap = |v: f32| (v * scale).round() / scale;
    icon.draw_scaled(
        p,
        egui::pos2(snap(track.left() + 24.), snap(track.center().y)),
        ink,
        0.85,
    );
    let name = line(ui, label, font_bold(14.), Color32::WHITE, 112.);
    p.galley(
        egui::pos2(track.left() + 44., track.center().y - name.size().y * 0.5),
        name,
        Color32::WHITE,
    );
    let n = line(ui, &count.to_string(), font_bold(12.), ink, 60.);
    let back = line(ui, "‹ Apps", font(12.), fade(ink, 0.9), 80.);
    p.galley(
        egui::pos2(
            track.right() - 18. - back.size().x,
            track.center().y - back.size().y * 0.5,
        ),
        back,
        ink,
    );
    let chip = Rect::from_center_size(
        egui::pos2(track.right() - 30. - 80., track.center().y),
        vec2(n.size().x + 14., 20.),
    );
    p.rect_filled(chip, 10., fade(accent, 0.3));
    p.galley(chip.center() - n.size() * 0.5, n, ink);
    tip(&response, "Back to Apps", "Esc");
    response.clicked()
}

pub fn view_switch(ui: &mut Ui, active: usize, counts: [usize; 2]) -> Option<usize> {
    let seg = vec2(126., 36.);
    let (track, _) = ui.allocate_exact_size(vec2(seg.x * 2. + 6., seg.y + 6.), Sense::hover());
    let mut well = Slab::new(track, 14., rgb(7, 10, 18));
    well.top = rgb(4, 6, 12);
    well.bottom = rgb(13, 17, 29);
    well.rim_top = Color32::from_black_alpha(160);
    well.rim_bottom = Color32::from_white_alpha(34);
    well.thickness = 0.;
    well.shadow = (0., 0., 0.);
    paint_slab(ui.painter(), &well);

    let slide = ui
        .ctx()
        .animate_value_with_time(ui.id().with("view_thumb"), active as f32, 0.16);
    let accent = mix(accent_cyan(), accent_violet(), slide);
    let thumb = Rect::from_min_size(track.min + vec2(3. + seg.x * slide, 2.), seg);
    let mut slab = Slab::new(thumb, 12., mix(rgb(30, 40, 64), accent, 0.3));
    slab.rim_top = mix(Color32::from_white_alpha(120), accent, 0.5);
    slab.rim_bottom = fade(accent, 0.5);
    slab.thickness = 3.;
    slab.glow = Some(fade(accent, 0.32));
    slab.wash = Some((thumb.center_bottom(), seg.x * 0.6, fade(accent, 0.5)));
    paint_slab(ui.painter(), &slab);

    let mut clicked = None;
    for (i, (icon, label)) in [(Icon::Apps, "Apps"), (Icon::Windows, "Windows")]
        .into_iter()
        .enumerate()
    {
        let rect = Rect::from_min_size(track.min + vec2(3. + seg.x * i as f32, 3.), seg);
        let response = ui.interact(rect, ui.id().with(("view", i)), Sense::click());
        let on = 1. - (slide - i as f32).abs().min(1.);
        let ink = mix(
            INK_DIM,
            Color32::WHITE,
            on.max(if response.hovered() { 0.6 } else { 0. }),
        );
        let p = ui.painter();
        let scale = ui.ctx().pixels_per_point();
        let snap = |v: f32| (v * scale).round() / scale;
        icon.draw_scaled(
            p,
            egui::pos2(snap(rect.left() + 22.), snap(rect.center().y - 1.)),
            ink,
            0.78,
        );
        let name = line(ui, label, font_bold(13.5), ink, 80.);
        let count = line(ui, &counts[i].to_string(), font(12.), fade(ink, 0.62), 60.);
        let x = rect.left() + 38.;
        let name_w = name.size().x;
        p.galley(
            egui::pos2(x, rect.center().y - name.size().y * 0.5 - 1.),
            name,
            ink,
        );
        p.galley(
            egui::pos2(
                x + name_w + 7.,
                rect.center().y - count.size().y * 0.5 - 0.5,
            ),
            count,
            ink,
        );
        let (tip_label, key, _) = icon.details();
        tip(&response, tip_label, key);
        if response.clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// A raised glass button with a text label.
pub fn glass_button(ui: &mut Ui, label: &str, width: f32, accent: Color32) -> Response {
    glass_icon_button(ui, None, label, width, accent)
}

/// A raised glass button with a glyph before its label.
pub fn glass_icon_button(
    ui: &mut Ui,
    icon: Option<Icon>,
    label: &str,
    width: f32,
    accent: Color32,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 36.), Sense::click());
    let lift = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("lift"), resp.hovered(), 0.1);
    let down = resp.is_pointer_button_down_on();
    let face = rect.translate(vec2(0., if down { 1.5 } else { -1.5 * lift }));
    let mut slab = Slab::new(face, 11., mix(rgb(28, 35, 54), accent, 0.2 + 0.2 * lift));
    slab.rim_top = mix(Color32::from_white_alpha(70), accent, 0.45 + 0.4 * lift);
    slab.rim_bottom = fade(accent, 0.3 + 0.3 * lift);
    slab.thickness = if down { 1. } else { 3. + lift };
    slab.shadow = (9. + 6. * lift, 3. + 2. * lift, 0.4);
    slab.glow = (lift > 0.01).then(|| fade(accent, 0.3 * lift));
    paint_slab(ui.painter(), &slab);
    let ink = mix(INK, Color32::WHITE, lift);
    let text = line(ui, label, font_bold(13.), ink, width - 16.);
    let glyph = if icon.is_some() { 24. } else { 0. };
    let x = face.center().x - (text.size().x + glyph) * 0.5;
    if let Some(icon) = icon {
        let tint = mix(mix(accent, INK, 0.3), Color32::WHITE, lift);
        icon.draw_scaled(
            ui.painter(),
            egui::pos2(x + 8., face.center().y - 0.5),
            tint,
            0.7,
        );
    }
    ui.painter().galley(
        egui::pos2(x + glyph, face.center().y - text.size().y * 0.5 - 0.5),
        text,
        ink,
    );
    resp
}

/// A pill switch with a knob that slides. Returns true when flipped.
pub fn toggle(ui: &mut Ui, on: &mut bool, label: &str) -> bool {
    let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), 32.), Sense::click());
    if response.clicked() {
        *on = !*on;
    }
    let t = ui
        .ctx()
        .animate_bool_with_time(response.id.with("on"), *on, 0.14);
    let hot = ui
        .ctx()
        .animate_bool_with_time(response.id.with("hot"), response.hovered(), 0.1);
    let p = ui.painter();
    p.text(
        row.left_center() - vec2(0., 0.5),
        egui::Align2::LEFT_CENTER,
        label,
        font(13.5),
        mix(INK_DIM, INK, 0.5 + 0.5 * hot.max(t)),
    );
    let track = Rect::from_center_size(row.right_center() - vec2(21., 0.), vec2(42., 22.));
    if t > 0. {
        paint_radial_glow(p, track.center(), 30., fade(accent_cyan(), 0.16 * t));
    }
    p.rect_filled(track, 11., mix(rgb(8, 11, 20), accent_cyan(), 0.75 * t));
    p.rect_stroke(
        track,
        11.,
        Stroke::new(
            1.0_f32,
            mix(
                Color32::from_white_alpha(40),
                Color32::WHITE,
                0.25 * t + 0.2 * hot,
            ),
        ),
        StrokeKind::Inside,
    );
    let knob = egui::pos2(
        lerp(track.left() + 11., track.right() - 11., t),
        track.center().y,
    );
    p.circle_filled(knob + vec2(0., 1.), 8.5, Color32::from_black_alpha(90));
    p.circle_filled(knob, 8., mix(INK_DIM, Color32::WHITE, 0.4 + 0.6 * t));
    response.clicked()
}

/// A glass slider from 0 to 1 with its value read out as a percentage.
/// Returns true while the value is changing.
pub fn slider(ui: &mut Ui, value: &mut f32, label: &str) -> bool {
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.), Sense::hover());
    let track = Rect::from_min_max(
        egui::pos2(row.left() + 130., row.center().y - 3.),
        egui::pos2(row.right() - 46., row.center().y + 3.),
    );
    let response = ui.interact(
        track.expand2(vec2(10., 12.)),
        ui.id().with(("slider", label)),
        Sense::click_and_drag(),
    );
    let before = *value;
    if let Some(pos) = response.interact_pointer_pos() {
        *value = ((pos.x - track.left()) / track.width().max(1.)).clamp(0., 1.);
    }
    let hot = ui.ctx().animate_bool_with_time(
        response.id.with("hot"),
        response.hovered() || response.dragged(),
        0.1,
    );
    let p = ui.painter();
    p.text(
        row.left_center(),
        egui::Align2::LEFT_CENTER,
        label,
        font(13.5),
        INK,
    );
    p.rect_filled(track, 3., rgb(8, 11, 20));
    let knob = egui::pos2(lerp(track.left(), track.right(), *value), track.center().y);
    let fill = Rect::from_min_max(track.min, egui::pos2(knob.x, track.bottom()));
    paint_vertical_gradient(
        p,
        fill,
        mix(accent_cyan(), Color32::WHITE, 0.2),
        accent_blue(),
    );
    paint_radial_glow(p, knob, 20., fade(accent_cyan(), 0.2 + 0.25 * hot));
    p.circle_filled(
        knob + vec2(0., 1.5),
        8.5 + hot,
        Color32::from_black_alpha(110),
    );
    p.circle_filled(knob, 8. + hot, mix(INK, Color32::WHITE, hot));
    p.circle_stroke(
        knob,
        8. + hot,
        Stroke::new(1.0_f32, fade(accent_cyan(), 0.8)),
    );
    p.text(
        row.right_center(),
        egui::Align2::RIGHT_CENTER,
        format!("{:.0}%", *value * 100.),
        font_bold(13.),
        INK,
    );
    *value != before
}

pub fn maximize(ctx: &egui::Context) {
    ctx.send_viewport_cmd(ViewportCommand::Maximized(
        !ctx.input(|i| i.viewport().maximized.unwrap_or(false)),
    ));
}

pub fn window_buttons(ui: &mut Ui) {
    if button(ui, Icon::Close) {
        ui.ctx().send_viewport_cmd(ViewportCommand::Close);
    }
    let max = ui.input(|i| i.viewport().maximized.unwrap_or(false));
    if button(ui, if max { Icon::Restore } else { Icon::Max }) {
        maximize(ui.ctx());
    }
    if button(ui, Icon::Min) {
        ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
    }
}

pub fn resize(ui: &mut Ui) {
    use egui::{CursorIcon as C, ResizeDirection as D};
    if ui.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    let screen = ui.ctx().screen_rect();
    let Some(p) = ui.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let x = if p.x < 6. {
        -1
    } else if p.x > screen.right() - 6. {
        1
    } else {
        0
    };
    let y = if p.y < 6. {
        -1
    } else if p.y > screen.bottom() - 6. {
        1
    } else {
        0
    };
    let (direction, cursor) = match (x, y) {
        (-1, -1) => (D::NorthWest, C::ResizeNwSe),
        (1, 1) => (D::SouthEast, C::ResizeNwSe),
        (-1, 1) => (D::SouthWest, C::ResizeNeSw),
        (1, -1) => (D::NorthEast, C::ResizeNeSw),
        (-1, 0) => (D::West, C::ResizeHorizontal),
        (1, 0) => (D::East, C::ResizeHorizontal),
        (0, -1) => (D::North, C::ResizeVertical),
        (0, 1) => (D::South, C::ResizeVertical),
        _ => return,
    };
    ui.ctx().set_cursor_icon(cursor);
    if ui.input(|i| i.pointer.primary_pressed()) {
        ui.ctx()
            .send_viewport_cmd(ViewportCommand::BeginResize(direction));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hover_describes_the_action_and_shortcut() {
        let ctx = egui::Context::default();
        apply_swivl_theme(&ctx);
        let mut labels = Vec::new();
        for frame in 0..30 {
            let input = egui::RawInput {
                time: Some(frame as f64 / 30.),
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(720., 520.))),
                events: vec![egui::Event::PointerMoved(egui::pos2(26., 26.))],
                ..Default::default()
            };
            let output = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    button(ui, Icon::Edit);
                });
            });
            for shape in output.shapes {
                if let egui::Shape::Text(text) = shape.shape {
                    labels.push(text.galley.text().to_string());
                }
            }
        }
        assert!(labels.iter().any(|t| t == "Rename window"), "{labels:?}");
        assert!(labels.iter().any(|t| t == "F2"));
    }
}
