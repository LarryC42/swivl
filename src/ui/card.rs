//! One card on the deck. Its icon is not placed on the glass, it is part of
//! it: the icon's own colour pools inside the slab, edges the rim and spills
//! a reflection onto the surface it stands on.
use super::controls::Icon;
use super::list::{Slot, TileShape, CARD_H, HERO_EXTRA};
use super::theme::*;
use crate::cache::icons::{IconSet, ICON_LARGE, ICON_SMALL};
use egui::{pos2, vec2, Color32, Rect, Response, Sense, Ui};

pub struct Chip {
    pub text: String,
    pub color: Color32,
}

impl Chip {
    pub fn new(text: impl Into<String>, color: Color32) -> Self {
        Self {
            text: text.into(),
            color,
        }
    }
}

pub struct CardModel<'a> {
    pub icon: Option<&'a IconSet>,
    pub title: &'a str,
    /// What it is. Shown on every card.
    pub subtitle: &'a str,
    /// Where it lives. Only the focused card has room for it.
    pub detail: &'a str,
    pub chips: &'a [Chip],
    pub pinned: bool,
    pub enter_hint: &'a str,
}

pub struct CardOutput {
    /// Left click selects, double click opens, right click asks for the menu.
    pub response: Response,
    pub tint: Color32,
}

pub fn show_card(ui: &mut Ui, slot: &Slot, model: &CardModel) -> CardOutput {
    let t = slot.hero;
    let response = ui.interact(slot.hit, ui.id().with(("card", slot.row)), Sense::click());
    let hover =
        ui.ctx()
            .animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.12);
    let tint = scheme_tint(model.icon.map_or(neutral_tint(), |i| i.tint));
    match slot.shape {
        TileShape::Hexagon => paint_cell(ui, slot, model, hover, tint),
        TileShape::Bubble => paint_bubble(ui, slot, model, hover, tint),
        _ => {}
    }
    if matches!(slot.shape, TileShape::Hexagon | TileShape::Bubble) {
        return CardOutput { response, tint };
    }
    let warp = slot.warp;
    let lit = (t + hover * 0.5).min(1.);
    // Distance from the focus line dims a card as it recedes.
    let far = slot.depth * (1. - lit);
    let bright = 1. - 0.5 * far;

    let rect = slot
        .rect
        .expand2(vec2(5. * t + 1.5 * hover, 0.))
        .translate(vec2(0., -1.5 * t - 0.5 * hover));
    let cy = rect.center().y;
    let left = warp.x(rect.left(), cy);
    let right = warp.x(rect.right(), cy);
    let scale = ui.ctx().pixels_per_point();
    let snap = |v: f32| (v * scale).round() / scale;

    let icon_size = lerp(ICON_SMALL, ICON_LARGE, t);
    let icon_rect = Rect::from_min_size(
        pos2(
            snap(left + lerp(13., 20., t)),
            snap(cy - icon_size * 0.5 - 5. * t),
        ),
        vec2(icon_size, icon_size),
    );

    let depth_shade = |c: Color32| mix(c, bg_deep(), 0.5 * far);
    let mut slab = Slab::new(rect, lerp(14., 20., t), rgb(22, 28, 44));
    slab.warp = warp;
    slab.top = depth_shade(mix(rgb(34, 42, 63), tint, 0.05 + 0.2 * lit));
    slab.bottom = depth_shade(mix(rgb(13, 17, 29), tint, 0.02 + 0.09 * lit));
    slab.wash = Some((
        icon_rect.center(),
        lerp(200., 460., t) + 60. * hover,
        fade(tint, (0.4 + 0.3 * lit) * bright),
    ));
    slab.rim_top = fade(
        mix(
            Color32::from_white_alpha(52),
            mix(tint, Color32::WHITE, 0.45),
            0.25 + 0.75 * lit,
        ),
        bright * (0.75 + 0.25 * lit),
    );
    slab.rim_bottom = fade(tint, (0.1 + 0.5 * lit) * bright);
    slab.thickness = 2.5 + 4. * t + hover;
    slab.edge = depth_shade(mix(rgb(5, 7, 13), tint, 0.1 + 0.2 * t));
    slab.shadow = (
        9. + 26. * t + 5. * hover,
        3. + 11. * t + 2. * hover,
        0.36 + 0.34 * t,
    );
    slab.glow = (t > 0.01).then(|| fade(tint, 0.5 * t));
    if slot.shape == TileShape::Patch {
        // A patch is part of the surface it lies on: square, and it casts
        // nothing on its neighbours.
        slab.radius = 6.;
        slab.shadow = (0., 0., 0.);
        slab.glow = None;
        slab.thickness = 0.;
    }
    if slot.shape == TileShape::Octagon {
        slab.rect = Rect::from_x_y_ranges(left..=right, rect.y_range());
        paint_gem(
            ui.painter(),
            &octagon(slab.rect, rect.height() * 0.3),
            &slab,
        );
    } else {
        paint_slab(ui.painter(), &slab);
    }

    let p = ui
        .painter()
        .with_clip_rect(rect.expand(1.).intersect(ui.clip_rect()));
    // An octagon keeps its height whatever it holds: the words sit in its
    // middle, as they would on a card made to measure.
    let rect = if matches!(slot.shape, TileShape::Octagon | TileShape::Patch) {
        Rect::from_center_size(rect.center(), vec2(rect.width(), CARD_H + HERO_EXTRA * t))
    } else {
        rect
    };
    // A soft highlight follows the pointer across the glass.
    if hover > 0. && slot.rect.width() - slot.hit.width() < 1. {
        if let Some(pointer) = response.hover_pos() {
            paint_radial_glow(
                &p,
                pointer,
                120.,
                fade(mix(tint, Color32::WHITE, 0.6), 0.05 * hover),
            );
        }
    }

    // --- Icon: lit from within, standing on the slab.
    paint_ellipse_glow(
        &p,
        icon_rect.center(),
        vec2(icon_size * 0.95, icon_size * 0.8),
        fade(tint, (0.2 + 0.16 * lit) * bright),
    );
    paint_ellipse_glow(
        &p,
        icon_rect.center_bottom() + vec2(0., 1.5),
        vec2(icon_size * 0.52, icon_size * 0.13),
        Color32::from_black_alpha((120. * bright) as u8),
    );
    if let Some(set) = model.icon {
        let tex = if icon_size > ICON_SMALL + 0.5 {
            &set.large
        } else {
            &set.small
        };
        let uv = Rect::from_min_max(pos2(0., 0.), pos2(1., 1.));
        if t > 0.05 {
            // Mirror image fading into the surface.
            let h = icon_size * 0.3;
            let mut mesh = egui::Mesh::with_texture(tex.id());
            let top = Color32::from_white_alpha((46. * t) as u8);
            let (x0, x1, y0) = (icon_rect.left(), icon_rect.right(), icon_rect.bottom() + 2.);
            for (pos, v, c) in [
                (pos2(x0, y0), 1., top),
                (pos2(x1, y0), 1., top),
                (pos2(x1, y0 + h), 0.7, Color32::TRANSPARENT),
                (pos2(x0, y0 + h), 0.7, Color32::TRANSPARENT),
            ] {
                mesh.vertices.push(egui::epaint::Vertex {
                    pos,
                    uv: pos2(if pos.x == x0 { 0. } else { 1. }, v),
                    color: c,
                });
            }
            mesh.indices = vec![0, 1, 2, 0, 2, 3];
            p.add(egui::Shape::mesh(mesh));
        }
        p.image(
            tex.id(),
            icon_rect,
            uv,
            Color32::from_gray((255. * bright) as u8),
        );
    }

    // --- Words.
    let x0 = icon_rect.right() + lerp(13., 18., t);
    let text_right = right - 16.;
    let room = (text_right - x0).max(40.);
    let ink = |c: Color32| fade(c, bright);
    let has_sub = !model.subtitle.is_empty();

    let mut extras = if model.pinned { 20. } else { 0. };
    for chip in model.chips {
        extras += line(ui, &chip.text, font_bold(9.5), INK, 160.).size().x + 12. + 5.;
    }
    let title_size = lerp(15., 20., t).round();
    let title = line(
        ui,
        model.title,
        font_bold(title_size),
        ink(mix(INK, Color32::WHITE, lit)),
        (room - extras).max(60.),
    );
    let title_cy = rect.top()
        + if has_sub {
            lerp(17.5, 25., t)
        } else {
            lerp(rect.height() * 0.5 - 0.5, 30., t)
        };
    let title_w = title.size().x;
    p.galley(pos2(x0, snap(title_cy - title.size().y * 0.5)), title, INK);
    let mut x = x0 + title_w + 9.;
    if model.pinned {
        Icon::Pin.draw_scaled(&p, pos2(x + 6., title_cy + 1.), ink(ACCENT_GOLD), 0.62);
        x += 20.;
    }
    for chip in model.chips {
        x += paint_chip(ui, pos2(x, title_cy + 0.5), &chip.text, chip.color, bright) + 5.;
    }

    if has_sub {
        let sub = line(
            ui,
            model.subtitle,
            font(lerp(12.5, 14., t).round()),
            ink(mix(INK_DIM, INK, 0.35 * lit)),
            room,
        );
        let sub_cy = rect.top() + lerp(37., 50., t);
        p.galley(pos2(x0, snap(sub_cy - sub.size().y * 0.5)), sub, INK_DIM);
    }
    if t > 0.05 {
        let row_cy = rect.top() + 74.;
        let hint_w = if model.enter_hint.is_empty() {
            0.
        } else {
            let label = line(ui, model.enter_hint, font(11.5), fade(INK_DIM, t), 120.);
            let w = label.size().x + 44.;
            let kx = right - 16. - w;
            let key_w = paint_keycap(ui, pos2(kx, row_cy), "Enter", t);
            p.galley(
                pos2(kx + key_w + 6., row_cy - label.size().y * 0.5 - 0.5),
                label,
                INK_DIM,
            );
            w + 20.
        };
        let detail = line(
            ui,
            model.detail,
            font(11.5),
            fade(mix(INK_FAINT, INK_DIM, 0.6), t),
            (right - 16. - hint_w - x0).max(40.),
        );
        p.galley(
            pos2(x0, snap(row_cy - detail.size().y * 0.5)),
            detail,
            INK_FAINT,
        );
    }

    CardOutput { response, tint }
}

/// A honeycomb cell: the icon is the card, with its name beneath.
fn paint_cell(ui: &mut Ui, slot: &Slot, model: &CardModel, hover: f32, tint: Color32) {
    let t = slot.hero;
    let lit = (t + hover * 0.5).min(1.);
    let far = slot.depth * (1. - lit);
    let bright = 1. - 0.5 * far;
    let rect = slot.rect.translate(vec2(0., -2. * t - hover));
    let depth_shade = |c: Color32| mix(c, bg_deep(), 0.5 * far);
    let icon_size = lerp(ICON_SMALL, ICON_LARGE, t);
    let scale = ui.ctx().pixels_per_point();
    let snap = |v: f32| (v * scale).round() / scale;
    let icon_rect = Rect::from_min_size(
        pos2(
            snap(rect.center().x - icon_size * 0.5),
            snap(rect.top() + rect.height() * 0.4 - icon_size * 0.5),
        ),
        vec2(icon_size, icon_size),
    );

    let mut slab = Slab::new(rect, rect.width() * 0.3, rgb(22, 28, 44));
    slab.top = depth_shade(mix(rgb(36, 45, 68), tint, 0.06 + 0.22 * lit));
    slab.bottom = depth_shade(mix(rgb(12, 16, 28), tint, 0.03 + 0.1 * lit));
    slab.wash = Some((
        icon_rect.center(),
        rect.width() * (0.75 + 0.35 * lit),
        fade(tint, (0.42 + 0.3 * lit) * bright),
    ));
    slab.rim_top = fade(
        mix(
            Color32::from_white_alpha(56),
            mix(tint, Color32::WHITE, 0.45),
            0.25 + 0.75 * lit,
        ),
        bright * (0.75 + 0.25 * lit),
    );
    slab.rim_bottom = fade(tint, (0.14 + 0.5 * lit) * bright);
    slab.thickness = 2.5 + 3. * t + hover;
    slab.edge = depth_shade(mix(rgb(5, 7, 13), tint, 0.1 + 0.2 * t));
    // Cells are facets of one surface: none casts a shadow or a halo
    // over its neighbours.
    slab.shadow = (0., 0., 0.);
    slab.glow = None;
    paint_gem(ui.painter(), &hexagon(rect), &slab);

    let p = ui.painter();
    paint_ellipse_glow(
        p,
        icon_rect.center(),
        vec2(icon_size * 0.95, icon_size * 0.8),
        fade(tint, (0.2 + 0.16 * lit) * bright),
    );
    paint_ellipse_glow(
        p,
        icon_rect.center_bottom() + vec2(0., 1.5),
        vec2(icon_size * 0.52, icon_size * 0.13),
        Color32::from_black_alpha((120. * bright) as u8),
    );
    if let Some(set) = model.icon {
        let tex = if icon_size > ICON_SMALL + 0.5 {
            &set.large
        } else {
            &set.small
        };
        p.image(
            tex.id(),
            icon_rect,
            Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
            Color32::from_gray((255. * bright) as u8),
        );
    }
    if model.pinned {
        let at = pos2(rect.center().x, rect.top() + rect.height() * 0.13);
        Icon::Pin.draw_scaled(p, at, fade(ACCENT_GOLD, bright), 0.5);
    }
    let name = line(
        ui,
        model.title,
        font_bold((lerp(11.5, 13.5, t) * 2.).round() / 2.),
        fade(mix(INK, Color32::WHITE, lit), bright),
        rect.width() * 0.76,
    );
    let y = rect.top() + rect.height() * lerp(0.71, 0.74, t);
    p.galley(
        pos2(
            snap(rect.center().x - name.size().x * 0.5),
            snap(y - name.size().y * 0.5),
        ),
        name,
        INK,
    );
}

/// A bubble: icon and name while it drifts; in focus it swells to hold
/// everything a hero card says.
fn paint_bubble(ui: &mut Ui, slot: &Slot, model: &CardModel, hover: f32, tint: Color32) {
    let t = slot.hero;
    let lit = (t + hover * 0.5).min(1.);
    let bright = 1. - 0.45 * slot.depth * (1. - lit);
    let c = slot.rect.center() - vec2(0., 1.5 * hover);
    let r = slot.rect.width() * 0.5;
    let p = ui.painter();
    paint_orb(
        p,
        c,
        r,
        tint,
        lit.max(if slot.selected { 0.6 } else { 0. }),
        bright,
    );

    let scale = ui.ctx().pixels_per_point();
    let snap = |v: f32| (v * scale).round() / scale;
    // Text on a bubble may be as wide as the chord at its height.
    let chord = |dy: f32| 2. * (r * r - dy * dy).max(0.).sqrt() * 0.86;
    let centred = |galley: std::sync::Arc<egui::Galley>, y: f32| {
        let at = pos2(
            snap(c.x - galley.size().x * 0.5),
            snap(y - galley.size().y * 0.5),
        );
        ui.painter().galley(at, galley, INK);
    };

    let icon_size = lerp(ICON_SMALL, ICON_LARGE, t);
    let icon_y = c.y + r * lerp(-0.17, -0.44, t);
    let icon_rect = Rect::from_min_size(
        pos2(snap(c.x - icon_size * 0.5), snap(icon_y - icon_size * 0.5)),
        vec2(icon_size, icon_size),
    );
    paint_ellipse_glow(
        p,
        icon_rect.center(),
        vec2(icon_size * 0.95, icon_size * 0.8),
        fade(tint, (0.2 + 0.16 * lit) * bright),
    );
    if let Some(set) = model.icon {
        let tex = if icon_size > ICON_SMALL + 0.5 {
            &set.large
        } else {
            &set.small
        };
        p.image(
            tex.id(),
            icon_rect,
            Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
            Color32::from_gray((255. * bright) as u8),
        );
    }
    if model.pinned {
        Icon::Pin.draw_scaled(p, pos2(c.x, c.y - r * 0.8), fade(ACCENT_GOLD, bright), 0.5);
    }
    let title_dy = r * lerp(0.46, 0.0, t);
    centred(
        line(
            ui,
            model.title,
            font_bold(lerp(12., 21., t).round()),
            fade(mix(INK, Color32::WHITE, lit), bright),
            chord(title_dy),
        ),
        c.y + title_dy,
    );

    // The rest appears as the bubble comes into focus.
    let seen = ((t - 0.5) * 2.).clamp(0., 1.);
    if seen <= 0.01 {
        return;
    }
    let mut y = c.y + r * 0.14;
    if !model.subtitle.is_empty() {
        centred(
            line(
                ui,
                model.subtitle,
                font(14.),
                fade(INK_DIM, seen),
                chord(y - c.y),
            ),
            y,
        );
        y += 23.;
    } else {
        y += 4.;
    }
    for part in model.detail.split("   ·   ").filter(|s| !s.is_empty()) {
        if y > c.y + r * 0.62 {
            break;
        }
        centred(
            line(
                ui,
                part,
                font(11.5),
                fade(mix(INK_FAINT, INK_DIM, 0.7), seen),
                chord(y - c.y),
            ),
            y,
        );
        y += 16.;
    }
    if !model.enter_hint.is_empty() && r > 110. {
        let label = line(ui, model.enter_hint, font(11.5), fade(INK_DIM, seen), 100.);
        let y = c.y + r * 0.78;
        let x = c.x - (label.size().x + 44.) * 0.5;
        let key_w = paint_keycap(ui, pos2(x, y), "Enter", seen);
        ui.painter().galley(
            pos2(x + key_w + 6., y - label.size().y * 0.5 - 0.5),
            label,
            INK_DIM,
        );
    }
}

/// The honeycomb has no room for words, so the focused item is spelled out
/// on a plate beneath it.
pub fn show_plate(ui: &mut Ui, rect: Rect, model: &CardModel) {
    let tint = scheme_tint(model.icon.map_or(neutral_tint(), |i| i.tint));
    let mut slab = Slab::new(rect, 15., rgb(20, 26, 41));
    slab.top = mix(rgb(32, 40, 60), tint, 0.2);
    slab.bottom = mix(rgb(12, 16, 28), tint, 0.08);
    slab.wash = Some((rect.left_center(), 420., fade(tint, 0.5)));
    slab.rim_top = mix(
        Color32::from_white_alpha(70),
        mix(tint, Color32::WHITE, 0.45),
        0.7,
    );
    slab.rim_bottom = fade(tint, 0.5);
    slab.thickness = 4.;
    slab.shadow = (22., 8., 0.5);
    slab.glow = Some(fade(tint, 0.25));
    paint_slab(ui.painter(), &slab);

    let p = ui.painter().with_clip_rect(rect);
    let x0 = rect.left() + 20.;
    let mid = rect.center().y;
    let hint_w = if model.enter_hint.is_empty() {
        0.
    } else {
        let label = line(ui, model.enter_hint, font(11.5), INK_DIM, 120.);
        let w = label.size().x + 44.;
        let kx = rect.right() - 18. - w;
        let key_w = paint_keycap(ui, pos2(kx, mid), "Enter", 1.);
        p.galley(
            pos2(kx + key_w + 6., mid - label.size().y * 0.5 - 0.5),
            label,
            INK_DIM,
        );
        w + 30.
    };
    let room = (rect.right() - 18. - hint_w - x0).max(60.);
    let mut extras = if model.pinned { 20. } else { 0. };
    for chip in model.chips {
        extras += line(ui, &chip.text, font_bold(9.5), INK, 160.).size().x + 17.;
    }
    let title = line(
        ui,
        model.title,
        font_bold(18.),
        Color32::WHITE,
        (room - extras).max(60.),
    );
    let title_cy = mid - 10.;
    let mut x = x0 + title.size().x + 9.;
    p.galley(pos2(x0, title_cy - title.size().y * 0.5), title, INK);
    if model.pinned {
        Icon::Pin.draw_scaled(&p, pos2(x + 6., title_cy + 1.), ACCENT_GOLD, 0.62);
        x += 20.;
    }
    for chip in model.chips {
        x += paint_chip(ui, pos2(x, title_cy + 0.5), &chip.text, chip.color, 1.) + 5.;
    }
    let words = match (model.subtitle.is_empty(), model.detail.is_empty()) {
        (false, false) => format!("{}   ·   {}", model.subtitle, model.detail),
        (false, true) => model.subtitle.to_string(),
        _ => model.detail.to_string(),
    };
    let sub = line(ui, &words, font(12.), mix(INK_FAINT, INK_DIM, 0.7), room);
    p.galley(pos2(x0, mid + 12. - sub.size().y * 0.5), sub, INK_DIM);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Layout;
    use crate::ui::list::{FocusList, Stage};

    /// A left click selects a card and a right click asks for its menu, in
    /// every layout; neither is mistaken for the other.
    #[test]
    fn left_and_right_clicks_are_told_apart() {
        for layout in Layout::ALL {
            for button in [egui::PointerButton::Primary, egui::PointerButton::Secondary] {
                let ctx = egui::Context::default();
                apply_swivl_theme(&ctx);
                let mut list = FocusList::default();
                let mut at = None;
                let mut actual = (false, false);
                for frame in 0..30 {
                    let mut input = egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(600., 300.))),
                        time: Some(frame as f64 / 20.),
                        ..Default::default()
                    };
                    if let Some(pos) = at {
                        input.events.push(egui::Event::PointerMoved(pos));
                        if frame >= 28 {
                            input.events.push(egui::Event::PointerButton {
                                pos,
                                button,
                                pressed: frame == 28,
                                modifiers: Default::default(),
                            });
                        }
                    }
                    let _ = ctx.run(input, |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            list.show(ui, Stage::new(layout, 0.75), 3, 0, false, |ui, slot| {
                                let out = show_card(
                                    ui,
                                    slot,
                                    &CardModel {
                                        icon: None,
                                        title: "Running window title",
                                        subtitle: "Some program",
                                        detail: "",
                                        chips: &[],
                                        pinned: false,
                                        enter_hint: "Switch",
                                    },
                                );
                                if slot.row == 0 {
                                    at = Some(slot.hit.center());
                                    actual =
                                        (out.response.clicked(), out.response.secondary_clicked());
                                }
                            });
                        });
                    });
                }
                let primary = button == egui::PointerButton::Primary;
                assert_eq!(actual, (primary, !primary), "{layout:?} {button:?}");
            }
        }
    }
}
