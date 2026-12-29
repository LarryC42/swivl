//! The settings panel: a pane of glass that swings in from the right edge
//! under the menu key, its sections following one after another. The stage
//! stays in view beside it, so a layout can be judged as it is picked.
use super::controls::{self, glass_icon_button, tip, Icon};
use super::theme::*;
use crate::model::{Backdrop, Layout, Scheme, UserConfig};
use egui::emath::TSTransform;
use egui::{pos2, vec2, Align2, Color32, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2};

const TABS: [&str; 4] = ["Layout", "Backdrop", "Library", "General"];
pub const TAB_LIBRARY: usize = 2;

#[derive(Default)]
pub struct Settings {
    pub open: bool,
    tab: usize,
    /// When Reset was first pressed; it must be pressed again to mean it.
    reset_armed: Option<f64>,
}

/// What the panel asks the app to do this frame.
#[derive(Default)]
pub struct SettingsOut {
    /// The config changed and should be saved.
    pub save: bool,
    /// The layout changed; deal the cards afresh.
    pub deal: bool,
    pub rescan: bool,
    /// Choose a folder and list its programs that are not in Swivl.
    pub add_folder: bool,
    /// Open the picker that sends the list of apps to another program.
    pub share: bool,
    pub reset: bool,
    pub hidden: bool,
    pub power: bool,
    pub about: bool,
}

pub struct SettingsInfo {
    pub apps: usize,
    pub hidden: usize,
    pub suggested: usize,
    pub scanning: bool,
}

impl Settings {
    pub fn toggle(&mut self) {
        self.open = !self.open;
        self.reset_armed = None;
    }

    /// Open on a given tab, or close if that tab is already showing.
    pub fn toggle_tab(&mut self, tab: usize) {
        self.open = !(self.open && self.tab == tab);
        self.tab = tab;
        self.reset_armed = None;
    }

    /// Step to the next or previous tab.
    pub fn turn(&mut self, forward: bool) {
        let n = TABS.len();
        self.tab = (self.tab + if forward { 1 } else { n - 1 }) % n;
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        config: &mut UserConfig,
        info: &SettingsInfo,
    ) -> SettingsOut {
        let mut out = SettingsOut::default();
        let id = egui::Id::new("swivl_settings");
        let t = ctx.animate_bool_with_time(id, self.open, 0.32);
        if t <= 0. {
            return out;
        }
        // Arrive with a little overshoot, leave without fuss.
        let slide = if self.open {
            ease_out_back(t)
        } else {
            smoothstep(t)
        };
        let screen = ctx.screen_rect();
        let top = screen.top() + 62.;

        // The title bar stays live above the scrim, so the menu key closes too.
        egui::Area::new(id.with("scrim"))
            .order(egui::Order::Middle)
            .fixed_pos(pos2(screen.left(), top - 4.))
            .show(ctx, |ui| {
                let size = vec2(screen.width(), (screen.bottom() - top + 4.).max(1.));
                let (rect, response) = ui.allocate_exact_size(size, Sense::click());
                paint_vertical_gradient(
                    ui.painter(),
                    Rect::from_min_size(rect.min, vec2(rect.width(), 18.)),
                    Color32::TRANSPARENT,
                    Color32::from_black_alpha((70. * t) as u8),
                );
                ui.painter().rect_filled(
                    rect.with_min_y(rect.top() + 18.),
                    0.,
                    Color32::from_black_alpha((70. * t) as u8),
                );
                if response.clicked() {
                    self.open = false;
                }
            });

        let width = (screen.width() - 24.).min(408.);
        let height = (screen.bottom() - 12. - top).max(200.);
        let left = screen.right() - 10. - width + (1. - slide) * (width + 40.);
        egui::Area::new(id.with("panel"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos2(left, top))
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::click());
                let mut slab = Slab::new(rect, 20., rgb(15, 20, 33));
                slab.top = rgb(24, 31, 49);
                slab.bottom = rgb(10, 13, 23);
                slab.wash = Some((rect.right_top(), 460., fade(accent_cyan(), 0.16)));
                slab.rim_top = mix(Color32::from_white_alpha(90), accent_cyan(), 0.5);
                slab.rim_bottom = fade(accent_cyan(), 0.3);
                slab.thickness = 5.;
                slab.shadow = (56., 20., 0.8 * t);
                slab.glow = Some(fade(accent_cyan(), 0.12 * t));
                paint_slab(ui.painter(), &slab);
                if t < 1. && self.open {
                    // A glint crosses the glass as it swings in.
                    let glint = pos2(
                        rect.left() + rect.width() * (1.5 * t - 0.25),
                        rect.center().y,
                    );
                    paint_ellipse_glow(
                        &ui.painter().with_clip_rect(rect),
                        glint,
                        vec2(90., height),
                        Color32::from_white_alpha((34. * (1. - t)) as u8),
                    );
                }

                let mut body = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(rect.shrink2(vec2(22., 18.)))
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                let ui = &mut body;
                ui.spacing_mut().item_spacing = vec2(8., 0.);
                ui.style_mut().interaction.selectable_labels = false;
                let seen = if self.open { t } else { 1. };

                cascade(ui, seen, 0, |ui| self.header(ui));
                ui.add_space(10.);
                cascade(ui, seen, 1, |ui| self.tabs(ui));
                ui.add_space(14.);
                let footer = 50.;
                let room = (ui.available_height() - footer).max(60.);
                cascade(ui, seen, 2, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt(("settings_tab", self.tab))
                        .max_height(room)
                        .min_scrolled_height(room)
                        .auto_shrink([false, false])
                        .show(ui, |ui| match self.tab {
                            0 => layout_tab(ui, config, &mut out),
                            1 => backdrop_tab(ui, config, &mut out),
                            TAB_LIBRARY => self.library_tab(ui, config, info, &mut out),
                            _ => general_tab(ui, config, &mut out),
                        });
                });
                ui.add_space(14.);
                cascade(ui, seen, 3, |ui| footer_row(ui, info, &mut out));
            });
        if out.hidden || out.power || out.about {
            self.open = false;
        }
        out
    }

    fn header(&mut self, ui: &mut Ui) {
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.), Sense::hover());
        let badge = Rect::from_min_size(row.min + vec2(0., 1.), vec2(36., 36.));
        let mut slab = Slab::new(badge, 11., mix(rgb(30, 40, 62), accent_cyan(), 0.3));
        slab.rim_top = mix(Color32::from_white_alpha(90), accent_cyan(), 0.6);
        slab.rim_bottom = fade(accent_cyan(), 0.4);
        slab.glow = Some(fade(accent_cyan(), 0.25));
        paint_slab(ui.painter(), &slab);
        Icon::Menu.draw_scaled(ui.painter(), badge.center(), Color32::WHITE, 0.8);
        ui.painter().text(
            row.left_center() + vec2(50., -1.),
            Align2::LEFT_CENTER,
            "Settings",
            font_bold(22.),
            Color32::WHITE,
        );
        let close = Rect::from_min_size(pos2(row.right() - 36., row.top() + 1.), vec2(36., 36.));
        if controls::icon_button_at(ui, close, Icon::Shut, 1.) {
            self.open = false;
        }
    }

    fn tabs(&mut self, ui: &mut Ui) {
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.), Sense::hover());
        let w = row.width() / TABS.len() as f32;
        let at = ui
            .ctx()
            .animate_value_with_time(ui.id().with("tab_at"), self.tab as f32, 0.18);
        let p = ui.painter().clone();
        p.line_segment(
            [row.left_bottom(), row.right_bottom()],
            Stroke::new(1.0_f32, Color32::from_white_alpha(26)),
        );
        let mark = Rect::from_min_size(
            pos2(row.left() + w * at + 10., row.bottom() - 2.),
            vec2(w - 20., 2.5),
        );
        paint_radial_glow(&p, mark.center(), w * 0.4, fade(accent_cyan(), 0.2));
        p.rect_filled(mark, 1.5, accent_cyan());
        for (i, name) in TABS.iter().enumerate() {
            let rect = Rect::from_min_size(
                pos2(row.left() + w * i as f32, row.top()),
                vec2(w, row.height()),
            );
            let response = ui.interact(rect, ui.id().with(("tab", i)), Sense::click());
            let on = 1. - (at - i as f32).abs().min(1.);
            let ink = mix(
                INK_DIM,
                Color32::WHITE,
                on.max(if response.hovered() { 0.6 } else { 0. }),
            );
            p.text(
                rect.center() - vec2(0., 2.),
                Align2::CENTER_CENTER,
                *name,
                font_bold(14.),
                ink,
            );
            tip(&response, name, "Ctrl+Tab");
            if response.clicked() {
                self.tab = i;
            }
        }
    }

    fn library_tab(
        &mut self,
        ui: &mut Ui,
        config: &mut UserConfig,
        info: &SettingsInfo,
        out: &mut SettingsOut,
    ) {
        caption(ui, "SCANNING");
        out.save |= controls::toggle(ui, &mut config.auto_scan, "Scan for apps when Swivl starts");
        ui.add_space(12.);
        caption(ui, "WHERE TO LOOK");
        let sources = &mut config.scan_sources;
        for (on, label) in [
            (&mut sources.taskbar, "Taskbar"),
            (&mut sources.pinned_start, "Pinned to Start"),
            (&mut sources.desktop, "Desktop"),
            (&mut sources.start_menu, "Start Menu"),
            (&mut sources.winx_cpl, "Win+X and Control Panel"),
            (&mut sources.path, "Programs on PATH"),
        ] {
            out.save |= controls::toggle(ui, on, label);
        }
        ui.add_space(14.);
        let now = ui.input(|i| i.time);
        if self.reset_armed.is_some_and(|at| now - at > 4.) {
            self.reset_armed = None;
        }
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 8.) * 0.5;
            let label = if info.scanning {
                "Scanning…"
            } else {
                "Scan now"
            };
            let scan = glass_icon_button(ui, Some(Icon::Scan), label, w, accent_cyan());
            tip(&scan, "Look again, keeping to the sources above", "Ctrl+R");
            out.rescan = scan.clicked() && !info.scanning;
            let armed = self.reset_armed.is_some();
            let label = if armed {
                "Click again to reset"
            } else {
                "Reset everything"
            };
            let reset = glass_icon_button(ui, Some(Icon::Reset), label, w, ACCENT_RED);
            tip(
                &reset,
                "Forget pins, aliases, usage and hidden apps",
                "Ctrl+Shift+R",
            );
            if reset.clicked() {
                if armed {
                    out.reset = true;
                    self.reset_armed = None;
                } else {
                    self.reset_armed = Some(now);
                }
            }
        });
        ui.add_space(8.);
        let folder = glass_icon_button(
            ui,
            Some(Icon::Scan),
            "Add from a folder…",
            ui.available_width(),
            ACCENT_GREEN,
        );
        tip(
            &folder,
            "List a folder's programs that are not in Swivl yet",
            "Ctrl+O",
        );
        out.add_folder = folder.clicked();
        ui.add_space(8.);
        let share = glass_icon_button(
            ui,
            Some(Icon::Send),
            "Send to…",
            ui.available_width(),
            accent_cyan(),
        );
        tip(
            &share,
            "Send the apps, or what another program sent, to a program",
            "Ctrl+S",
        );
        out.share = share.clicked();
        ui.add_space(10.);
        note(
            ui,
            &format!("{} apps, tools and places in the list", info.apps),
        );
        note(ui, "Drop a folder on Swivl to do the same.");
    }
}

/// Run one section of the panel, trailing the panel's own arrival: each
/// section fades up and slides in a beat after the one before it.
fn cascade(ui: &mut Ui, t: f32, order: usize, add: impl FnOnce(&mut Ui)) {
    let e = smoothstep(t * 1.9 - 0.35 - order as f32 * 0.14);
    if e >= 1. {
        add(ui);
        return;
    }
    let start = ui.painter().add(Shape::Noop);
    ui.scope(|ui| {
        ui.set_opacity(e);
        add(ui);
    });
    transform_since(
        ui,
        start,
        TSTransform::from_translation(vec2(44. * (1. - e), 0.)),
    );
}

fn caption(ui: &mut Ui, text: &str) {
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.), Sense::hover());
    ui.painter().text(
        row.left_center() - vec2(0., 2.),
        Align2::LEFT_CENTER,
        text,
        font_bold(10.5),
        mix(INK_FAINT, accent_cyan(), 0.45),
    );
}

fn note(ui: &mut Ui, text: &str) {
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.), Sense::hover());
    let words = line(ui, text, font(12.), INK_FAINT, row.width());
    ui.painter().galley(
        pos2(row.left(), row.center().y - words.size().y * 0.5),
        words,
        INK_FAINT,
    );
}

fn layout_tab(ui: &mut Ui, config: &mut UserConfig, out: &mut SettingsOut) {
    caption(ui, "ARRANGEMENT");
    const ACROSS: usize = 3;
    let gap = 8.;
    let w = (ui.available_width() - gap * (ACROSS as f32 - 1.)) / ACROSS as f32;
    let size = vec2(w, 100.);
    let rows = Layout::ALL.len().div_ceil(ACROSS);
    let (grid, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), rows as f32 * (size.y + gap) - gap),
        Sense::hover(),
    );
    for (i, layout) in Layout::ALL.into_iter().enumerate() {
        let rect = Rect::from_min_size(
            grid.min
                + vec2(
                    (i % ACROSS) as f32 * (w + gap),
                    (i / ACROSS) as f32 * (size.y + gap),
                ),
            size,
        );
        let response = ui.interact(rect, ui.id().with(("layout", i)), Sense::click());
        let on = ui.ctx().animate_bool_with_time(
            response.id.with("on"),
            config.look.layout == layout,
            0.16,
        );
        let hot = ui
            .ctx()
            .animate_bool_with_time(response.id.with("hot"), response.hovered(), 0.1);
        let face = rect.translate(vec2(0., -1.5 * hot));
        let mut slab = Slab::new(
            face,
            13.,
            mix(rgb(20, 26, 42), accent_cyan(), 0.04 * hot + 0.14 * on),
        );
        slab.rim_top = mix(
            Color32::from_white_alpha(50),
            accent_cyan(),
            0.3 * hot + 0.7 * on,
        );
        slab.rim_bottom = fade(accent_cyan(), 0.1 + 0.2 * hot + 0.5 * on);
        slab.thickness = 3.;
        slab.glow = (on > 0.01).then(|| fade(accent_cyan(), 0.26 * on));
        paint_slab(ui.painter(), &slab);
        let picture = Rect::from_min_max(
            face.min + vec2(8., 8.),
            pos2(face.right() - 8., face.bottom() - 28.),
        );
        paint_thumbnail(
            &ui.painter().with_clip_rect(picture),
            picture,
            layout,
            hot.max(on),
        );
        ui.painter().text(
            pos2(face.center().x, face.bottom() - 14.),
            Align2::CENTER_CENTER,
            layout.name(),
            font_bold(12.),
            mix(INK_DIM, Color32::WHITE, hot.max(on)),
        );
        tip(&response, layout.blurb(), "Ctrl+L");
        if response.clicked() && config.look.layout != layout {
            config.look.layout = layout;
            out.save = true;
            out.deal = true;
        }
    }
    ui.add_space(8.);
    note(ui, config.look.layout.blurb());
    ui.add_space(12.);
    caption(ui, "STAGE");
    if controls::slider(ui, &mut config.look.curvature, "Curvature") {
        out.save = true;
    }
    ui.add_space(8.);
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.), Sense::hover());
    let mut x = row.left();
    for key in ["Ctrl", "L"] {
        x += paint_keycap(ui, pos2(x, row.center().y), key, 0.9) + 3.;
    }
    let words = line(
        ui,
        "steps through the arrangements",
        font(12.),
        INK_FAINT,
        row.right() - x - 6.,
    );
    ui.painter().galley(
        pos2(x + 5., row.center().y - words.size().y * 0.5 - 0.5),
        words,
        INK_FAINT,
    );
}

/// The twelve colour schemes, each shown in its own colours.
fn scheme_picker(ui: &mut Ui, config: &mut UserConfig, out: &mut SettingsOut) {
    caption(ui, "COLOR");
    const ACROSS: usize = 4;
    let gap = 8.;
    let w = (ui.available_width() - gap * (ACROSS as f32 - 1.)) / ACROSS as f32;
    let size = vec2(w, 48.);
    let rows = Scheme::ALL.len().div_ceil(ACROSS);
    let (grid, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), rows as f32 * (size.y + gap) - gap),
        Sense::hover(),
    );
    let now = config.look.scheme_now();
    for (i, scheme) in Scheme::ALL.into_iter().enumerate() {
        let rect = Rect::from_min_size(
            grid.min
                + vec2(
                    (i % ACROSS) as f32 * (w + gap),
                    (i / ACROSS) as f32 * (size.y + gap),
                ),
            size,
        );
        if !ui.is_rect_visible(rect) {
            continue;
        }
        let response = ui.interact(rect, ui.id().with(("scheme", i)), Sense::click());
        let on = ui
            .ctx()
            .animate_bool_with_time(response.id.with("on"), now == scheme, 0.16);
        let hot = ui
            .ctx()
            .animate_bool_with_time(response.id.with("hot"), response.hovered(), 0.1);
        let own = |colour| recolor(scheme, colour);
        let accent = own(ACCENT_CYAN);
        let face = rect.translate(vec2(0., -1.5 * hot));
        let mut slab = Slab::new(
            face,
            11.,
            mix(own(Color32::from_rgb(20, 26, 42)), accent, 0.14 * on),
        );
        slab.rim_top = mix(Color32::from_white_alpha(50), accent, 0.3 * hot + 0.7 * on);
        slab.rim_bottom = fade(accent, 0.1 + 0.2 * hot + 0.5 * on);
        slab.thickness = 3.;
        slab.glow = (on > 0.01).then(|| fade(accent, 0.26 * on));
        paint_slab(ui.painter(), &slab);
        // Its three accents, side by side.
        let band = Rect::from_min_max(
            face.min + vec2(8., 8.),
            pos2(face.right() - 8., face.top() + 20.),
        );
        let third = band.width() / 3.;
        for (n, colour) in [ACCENT_CYAN, ACCENT_BLUE, ACCENT_VIOLET]
            .into_iter()
            .enumerate()
        {
            let part = Rect::from_min_size(
                band.min + vec2(third * n as f32, 0.),
                vec2(third + if n < 2 { 0.5 } else { 0. }, band.height()),
            );
            let round = egui::CornerRadius {
                nw: if n == 0 { 5 } else { 0 },
                sw: if n == 0 { 5 } else { 0 },
                ne: if n == 2 { 5 } else { 0 },
                se: if n == 2 { 5 } else { 0 },
            };
            ui.painter().rect_filled(part, round, own(colour));
        }
        ui.painter().text(
            pos2(face.center().x, face.bottom() - 13.),
            Align2::CENTER_CENTER,
            scheme.name(),
            font_bold(11.),
            mix(INK_DIM, Color32::WHITE, hot.max(on)),
        );
        if response.clicked() && (config.look.seasonal || config.look.scheme != scheme) {
            // Picking a colour by hand ends following the season.
            config.look.scheme = scheme;
            config.look.seasonal = false;
            out.save = true;
        }
    }
    ui.add_space(6.);
    out.save |= controls::toggle(
        ui,
        &mut config.look.seasonal,
        "Seasonal: change with the time of year",
    );
    ui.add_space(12.);
}

fn backdrop_tab(ui: &mut Ui, config: &mut UserConfig, out: &mut SettingsOut) {
    scheme_picker(ui, config, out);
    caption(ui, "IN THE AIR");
    const ACROSS: usize = 3;
    let gap = 8.;
    let w = (ui.available_width() - gap * (ACROSS as f32 - 1.)) / ACROSS as f32;
    let size = vec2(w, 68.);
    let rows = Backdrop::ALL.len().div_ceil(ACROSS);
    let (grid, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), rows as f32 * (size.y + gap) - gap),
        Sense::hover(),
    );
    let time = ui.input(|i| i.time);
    // The swatches are the effects themselves, running.
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(33));
    for (i, kind) in Backdrop::ALL.into_iter().enumerate() {
        let rect = Rect::from_min_size(
            grid.min
                + vec2(
                    (i % ACROSS) as f32 * (w + gap),
                    (i / ACROSS) as f32 * (size.y + gap),
                ),
            size,
        );
        if !ui.is_rect_visible(rect) {
            continue;
        }
        let response = ui.interact(rect, ui.id().with(("backdrop", i)), Sense::click());
        let on = ui.ctx().animate_bool_with_time(
            response.id.with("on"),
            config.look.backdrop == kind,
            0.16,
        );
        let hot = ui
            .ctx()
            .animate_bool_with_time(response.id.with("hot"), response.hovered(), 0.1);
        let face = rect.translate(vec2(0., -1.5 * hot));
        let mut slab = Slab::new(face, 13., mix(rgb(20, 26, 42), accent_cyan(), 0.14 * on));
        slab.rim_top = mix(
            Color32::from_white_alpha(50),
            accent_cyan(),
            0.3 * hot + 0.7 * on,
        );
        slab.rim_bottom = fade(accent_cyan(), 0.1 + 0.2 * hot + 0.5 * on);
        slab.thickness = 3.;
        slab.glow = (on > 0.01).then(|| fade(accent_cyan(), 0.26 * on));
        paint_slab(ui.painter(), &slab);
        let picture = Rect::from_min_max(
            face.min + vec2(6., 6.),
            pos2(face.right() - 6., face.bottom() - 24.),
        );
        let p = ui
            .painter()
            .with_clip_rect(picture.intersect(ui.clip_rect()));
        p.rect_filled(picture, 8., bg_deep());
        super::backdrop::paint_effect(
            &p,
            picture,
            time,
            if kind == Backdrop::Dust {
                Backdrop::Snow
            } else {
                kind
            },
        );
        ui.painter().text(
            pos2(face.center().x, face.bottom() - 12.),
            Align2::CENTER_CENTER,
            kind.name(),
            font_bold(11.),
            mix(INK_DIM, Color32::WHITE, hot.max(on)),
        );
        if response.clicked() && config.look.backdrop != kind {
            config.look.backdrop = kind;
            out.save = true;
        }
    }
}

fn general_tab(ui: &mut Ui, config: &mut UserConfig, out: &mut SettingsOut) {
    caption(ui, "INTERFACE");
    out.save |= controls::toggle(
        ui,
        &mut config.look.hints,
        "Keyboard hints along the bottom",
    );
    out.save |= controls::toggle(ui, &mut config.look.tooltips, "Tooltips on hover");
    ui.add_space(12.);
    caption(ui, "GOOD TO KNOW");
    for (keys, words) in [
        (&["Right click"][..], "or F4 opens the menu around a card"),
        (&["Ctrl", ","][..], "opens and closes these settings"),
        (&["Ctrl", "S"][..], "sends an app or the list to a program"),
        (
            &["Ctrl", "Shift", "H"][..],
            "shows the apps you have hidden",
        ),
    ] {
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.), Sense::hover());
        let mut x = row.left();
        for key in keys {
            x += paint_keycap(ui, pos2(x, row.center().y), key, 0.9) + 3.;
        }
        let words = line(ui, words, font(12.), INK_DIM, row.right() - x - 6.);
        ui.painter().galley(
            pos2(x + 5., row.center().y - words.size().y * 0.5 - 0.5),
            words,
            INK_DIM,
        );
    }
}

/// The places the old title-bar keys led to.
fn footer_row(ui: &mut Ui, info: &SettingsInfo, out: &mut SettingsOut) {
    ui.horizontal(|ui| {
        let w = (ui.available_width() - 16.) / 3.;
        let label = if info.hidden > 0 {
            format!("Hidden  {}", info.hidden)
        } else {
            "Hidden".into()
        };
        let accent = if info.suggested > 0 {
            ACCENT_GOLD
        } else {
            INK_FAINT
        };
        let hidden = glass_icon_button(ui, Some(Icon::Hidden), &label, w, accent);
        if info.suggested > 0 {
            // The same nudge the menu key carries: there is clutter to put away.
            let dot = hidden.rect.right_top() + vec2(-6., 4.);
            ui.painter().circle_filled(dot, 4.5, bg_deep());
            ui.painter().circle_filled(dot, 3.2, ACCENT_GOLD);
        }
        tip(
            &hidden,
            "Apps you have hidden, and clutter Swivl suggests hiding",
            "Ctrl+Shift+H",
        );
        out.hidden = hidden.clicked();
        let power = glass_icon_button(ui, Some(Icon::Power), "Power", w, ACCENT_RED);
        tip(&power, "Power and session", "F12");
        out.power = power.clicked();
        let about = glass_icon_button(ui, Some(Icon::Info), "About", w, accent_cyan());
        tip(&about, "About Swivl and licenses", "F1");
        out.about = about.clicked();
    });
}

/// A miniature of a layout: enough to tell them apart at a glance.
fn paint_thumbnail(p: &egui::Painter, rect: Rect, layout: Layout, lit: f32) {
    let rest = mix(rgb(52, 66, 98), accent_cyan(), 0.12 * lit);
    let hero = mix(
        mix(accent_blue(), accent_cyan(), 0.5),
        Color32::WHITE,
        0.15 + 0.2 * lit,
    );
    let c = rect.center();
    let (w, h) = (rect.width(), rect.height());
    let bar = |center: Pos2, size: Vec2, color: Color32| {
        p.rect_filled(
            Rect::from_center_size(center, size),
            size.y.min(6.) * 0.4,
            color,
        );
    };
    match layout {
        Layout::Deck => {
            for i in -2..=2i32 {
                let far = i.abs() as f32;
                let y = c.y + i as f32 * 11. + i.signum() as f32 * 3.;
                let size = vec2(w * (0.92 - 0.04 * far), if i == 0 { 13. } else { 7. });
                bar(
                    pos2(c.x, y),
                    size,
                    if i == 0 {
                        hero
                    } else {
                        fade(rest, 1. - 0.25 * far)
                    },
                );
            }
        }
        Layout::Cylinder => {
            for i in -3..=3i32 {
                let a = i as f32 * 0.42;
                let size = vec2(w * (0.8 - 0.14 * (1. - a.cos())), (11. * a.cos()).max(2.));
                let color = if i == 0 { hero } else { fade(rest, a.cos()) };
                bar(pos2(c.x, c.y + h * 0.5 * a.sin()), size, color);
            }
            for side in [-1., 1.] {
                let pts = (0..=12)
                    .map(|i| {
                        let a = lerp(-1.3, 1.3, i as f32 / 12.);
                        pos2(
                            c.x + side * w * (0.47 - 0.07 * (1. - a.cos())),
                            c.y + h * 0.52 * a.sin(),
                        )
                    })
                    .collect();
                p.add(Shape::line(
                    pts,
                    Stroke::new(1.2_f32, fade(accent_cyan(), 0.4 + 0.4 * lit)),
                ));
            }
        }
        Layout::Lattice => {
            for row in -1..=1i32 {
                let y = c.y + row as f32 * 19.;
                let widths: &[f32] = if row == 0 {
                    &[0.2, 0.52, 0.2]
                } else {
                    &[0.3, 0.3, 0.3]
                };
                let mut x = rect.left() + w * 0.02;
                for (i, share) in widths.iter().enumerate() {
                    let tile = Rect::from_min_size(pos2(x, y - 7.), vec2(w * share, 14.));
                    let color = if row == 0 && i == 1 { hero } else { rest };
                    p.add(Shape::convex_polygon(
                        octagon(tile, 4.),
                        color,
                        Stroke::NONE,
                    ));
                    x += w * (share + 0.02);
                }
            }
        }
        Layout::Honeycomb => {
            let cell = 19.;
            for row in -2..=2i32 {
                for col in -3..=3i32 {
                    let x =
                        c.x + (col as f32 + 0.5 * row.rem_euclid(2) as f32) * cell - cell * 0.25;
                    let at = pos2(x, c.y + row as f32 * cell * 0.87);
                    let focus = row == 0 && col == 0;
                    let size = if focus { cell * 1.15 } else { cell * 0.9 };
                    let cell_rect = Rect::from_center_size(at, vec2(size, size * 1.1547));
                    let color = if focus { hero } else { rest };
                    p.add(Shape::convex_polygon(
                        hexagon(cell_rect),
                        color,
                        Stroke::NONE,
                    ));
                }
            }
        }
        Layout::Bubbles => {
            let bubble = |at: Pos2, r: f32, color: Color32| {
                p.circle_filled(at, r, fade(color, 0.45));
                p.circle_stroke(at, r, Stroke::new(1.2_f32, color));
                p.circle_filled(
                    at - vec2(r * 0.35, r * 0.4),
                    r * 0.18,
                    Color32::from_white_alpha(130),
                );
            };
            for (dx, dy, r) in [
                (-0.36, -0.2, 7.),
                (-0.3, 0.26, 9.),
                (-0.44, 0.04, 5.),
                (0.33, -0.24, 9.),
                (0.4, 0.12, 6.),
                (0.28, 0.32, 5.),
            ] {
                bubble(c + vec2(dx * w, dy * h), r, rest);
            }
            bubble(c, h * 0.36, hero);
        }
        Layout::Infinity => {
            let curve = |s: f32| c + vec2(w * 0.44 * s.sin(), h * 0.36 * (2. * s).sin());
            let pts = (0..=64)
                .map(|i| {
                    curve(lerp(
                        -std::f32::consts::PI,
                        std::f32::consts::PI,
                        i as f32 / 64.,
                    ))
                })
                .collect();
            p.add(Shape::line(
                pts,
                Stroke::new(5.0_f32, fade(accent_cyan(), 0.22 + 0.2 * lit)),
            ));
            for i in 1..=4 {
                for side in [-1., 1.] {
                    let s = side * (0.75 + 0.42 * i as f32);
                    bar(curve(s), vec2(15., 9.), rest);
                }
            }
            bar(c, vec2(w * 0.42, 15.), hero);
        }
        Layout::Orbit => {
            for (k, n) in [(0.5, 4), (0.78, 6), (1., 8)] {
                let axes = vec2(w * 0.47, h * 0.42) * k;
                p.add(egui::epaint::EllipseShape::stroke(
                    c,
                    axes,
                    Stroke::new(1.2_f32, fade(accent_cyan(), 0.3 + 0.3 * lit)),
                ));
                for i in 0..n {
                    let a = (i as f32 + 0.5) * std::f32::consts::TAU / n as f32;
                    bar(
                        c + vec2(axes.x * a.cos(), axes.y * a.sin()),
                        vec2(13., 7.),
                        rest,
                    );
                }
            }
            bar(c, vec2(w * 0.3, 13.), hero);
        }
        Layout::Arena => {
            for row in 0..3 {
                let y = rect.top() + 9. + row as f32 * 13.;
                let n = 5 - row;
                let pts = (0..=16)
                    .map(|i| {
                        let out = lerp(-1., 1., i as f32 / 16.);
                        pos2(c.x + out * w * 0.5, y + 6. + 5. * out * out)
                    })
                    .collect();
                p.add(Shape::line(
                    pts,
                    Stroke::new(1.2_f32, fade(accent_cyan(), 0.3 + 0.3 * lit)),
                ));
                for i in 0..n {
                    let out = (i as f32 + 0.5) / n as f32 * 2. - 1.;
                    bar(
                        pos2(c.x + out * w * 0.46, y + 5. * out * out),
                        vec2(w * 0.7 / n as f32, 7.),
                        rest,
                    );
                }
            }
            bar(pos2(c.x, rect.bottom() - 11.), vec2(w * 0.4, 14.), hero);
        }
        Layout::Sphere => {
            let r = h * 0.56;
            let ball = c + vec2(0., h * 0.06);
            paint_radial_glow(p, ball, r * 1.3, fade(accent_blue(), 0.3 + 0.2 * lit));
            p.circle_filled(ball, r, rgb(12, 17, 30));
            p.circle_stroke(ball, r, Stroke::new(1.2_f32, fade(accent_cyan(), 0.6)));
            for row in -2..=2i32 {
                let lat = row as f32 * 0.42;
                for col in -2..=2i32 {
                    let lon = (col as f32 + 0.5 * row.rem_euclid(2) as f32 - 0.25) * 0.62;
                    if lon.abs() > 1.4 {
                        continue;
                    }
                    let at = ball + vec2(r * lon.sin() * lat.cos(), r * lat.sin());
                    let size = vec2(r * 0.52 * lon.cos() * lat.cos(), r * 0.3 * lat.cos());
                    let focus = row == 0 && col == 0;
                    bar(
                        at,
                        size,
                        if focus {
                            hero
                        } else {
                            fade(rest, lon.cos() * lat.cos())
                        },
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(
        ctx: &egui::Context,
        settings: &mut Settings,
        config: &mut UserConfig,
        time: f64,
        click: Option<(Pos2, bool)>,
    ) -> SettingsOut {
        let mut events = Vec::new();
        if let Some((pos, pressed)) = click {
            events.push(egui::Event::PointerMoved(pos));
            events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            });
        }
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000., 700.))),
            time: Some(time),
            predicted_dt: 0.1,
            events,
            ..Default::default()
        };
        let info = SettingsInfo {
            apps: 3,
            hidden: 0,
            suggested: 0,
            scanning: false,
        };
        let mut out = SettingsOut::default();
        let _ = ctx.run(input, |ctx| out = settings.show(ctx, config, &info));
        out
    }

    /// The panel opens on the layouts; clicking one picks it and asks for a save.
    #[test]
    fn picking_a_layout_changes_the_config() {
        let ctx = egui::Context::default();
        apply_swivl_theme(&ctx);
        let mut settings = Settings::default();
        let mut config = UserConfig::default();
        settings.toggle();
        for step in 0..12 {
            frame(&ctx, &mut settings, &mut config, step as f64 * 0.1, None);
        }
        // Panel: 408 wide against the right edge; grid starts under header and tabs.
        // The second thumbnail of the top row is the drum.
        let pos = pos2(
            1000. - 10. - 408. + 22. + 124. + 60.,
            62. + 18. + 38. + 10. + 34. + 14. + 22. + 50.,
        );
        frame(&ctx, &mut settings, &mut config, 1.3, Some((pos, true)));
        let out = frame(&ctx, &mut settings, &mut config, 1.4, Some((pos, false)));
        assert_eq!(config.look.layout, Layout::Cylinder);
        assert!(out.save && out.deal);
        assert!(settings.open);
    }
}
