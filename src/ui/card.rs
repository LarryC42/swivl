//! One card on the deck. Its icon is not placed on the glass, it is part of
//! it: the icon's own colour pools inside the slab, edges the rim and spills
//! a reflection onto the surface it stands on.
use super::controls::{icon_button_at, Icon};
use super::list::Slot;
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
    /// Right-to-left, like the keys on the card.
    pub actions: &'a [Icon],
    pub enter_hint: &'a str,
}

pub struct CardOutput {
    pub response: Response,
    pub action: Option<Icon>,
    pub tint: Color32,
}

pub fn show_card(ui: &mut Ui, slot: &Slot, model: &CardModel) -> CardOutput {
    let t = slot.hero;
    let response = ui.interact(slot.rect, ui.id().with(("card", slot.row)), Sense::click());
    let hover = ui
        .ctx()
        .animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.12);
    let tint = model.icon.map_or(NEUTRAL_TINT, |i| i.tint);
    let warp = slot.warp;
    let lit = (t + hover * 0.5).min(1.);
    // Distance from the focus line dims a card as it recedes.
    let far = warp.depth(slot.rect.center().y) * (1. - lit);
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

    let depth_shade = |c: Color32| mix(c, BG_DEEP, 0.5 * far);
    let mut slab = Slab::new(rect, lerp(14., 20., t), Color32::from_rgb(22, 28, 44));
    slab.warp = warp;
    slab.top = depth_shade(mix(Color32::from_rgb(34, 42, 63), tint, 0.05 + 0.2 * lit));
    slab.bottom = depth_shade(mix(Color32::from_rgb(13, 17, 29), tint, 0.02 + 0.09 * lit));
    slab.wash = Some((
        icon_rect.center(),
        lerp(200., 460., t) + 60. * hover,
        fade(tint, (0.4 + 0.3 * lit) * bright),
    ));
    slab.rim_top = fade(
        mix(Color32::from_white_alpha(52), mix(tint, Color32::WHITE, 0.45), 0.25 + 0.75 * lit),
        bright * (0.75 + 0.25 * lit),
    );
    slab.rim_bottom = fade(tint, (0.1 + 0.5 * lit) * bright);
    slab.thickness = 2.5 + 4. * t + hover;
    slab.edge = depth_shade(mix(Color32::from_rgb(5, 7, 13), tint, 0.1 + 0.2 * t));
    slab.shadow = (9. + 26. * t + 5. * hover, 3. + 11. * t + 2. * hover, 0.36 + 0.34 * t);
    slab.glow = (t > 0.01).then(|| fade(tint, 0.5 * t));
    paint_slab(ui.painter(), &slab);

    let p = ui.painter().with_clip_rect(rect.expand(1.).intersect(ui.clip_rect()));
    // A soft highlight follows the pointer across the glass.
    if hover > 0. {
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

    // --- Actions slide in when the card is focused or under the pointer.
    let reveal = t.max(hover);
    let button = lerp(32., 36., t);
    let actions_w = model.actions.len() as f32 * (button + 7.) + 8.;
    let mut action = None;
    if reveal > 0.02 {
        let y = rect.top() + lerp(rect.height() * 0.5, 31., t) - button * 0.5;
        for (i, icon) in model.actions.iter().enumerate() {
            let x = right - 13. - button - i as f32 * (button + 7.) + 8. * (1. - reveal);
            let r = Rect::from_min_size(pos2(x, y), vec2(button, button));
            if icon_button_at(ui, r, *icon, reveal) {
                action = Some(*icon);
            }
        }
    }

    // --- Words.
    let x0 = icon_rect.right() + lerp(13., 18., t);
    let text_right = right - 16. - if reveal > 0.02 { actions_w } else { 0. };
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
        p.galley(pos2(x0, snap(row_cy - detail.size().y * 0.5)), detail, INK_FAINT);
    }

    CardOutput {
        response,
        action,
        tint,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::list::FocusList;

    /// Clicking an action key must not also activate the card beneath it.
    #[test]
    fn card_and_action_clicks_are_exclusive() {
        for (x, expected) in [(120., (true, false)), (555., (false, true))] {
            let ctx = egui::Context::default();
            apply_swivl_theme(&ctx);
            let mut list = FocusList::default();
            let mut actual = (false, false);
            let pos = pos2(x, 50.);
            for frame in 0..30 {
                let mut input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(600., 300.))),
                    time: Some(frame as f64 / 20.),
                    ..Default::default()
                };
                input.events.push(egui::Event::PointerMoved(pos));
                if frame >= 28 {
                    input.events.push(egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: frame == 28,
                        modifiers: Default::default(),
                    });
                }
                let _ = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        list.show(ui, 3, 0, false, |ui, slot| {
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
                                    actions: &[Icon::Edit],
                                    enter_hint: "Switch",
                                },
                            );
                            if slot.row == 0 {
                                actual = (out.response.clicked(), out.action.is_some());
                            }
                        });
                    });
                });
            }
            assert_eq!(actual, expected, "pointer at {x}");
        }
    }
}
