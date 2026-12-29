//! The menu around a card: a dome of glass that swells over the card, with
//! a fan of wedges down its far side. Each wedge names its action and has a
//! callout with its key and what it does; the side facing the card is left
//! open so the card stays in view.
use super::controls::Icon;
use super::theme::*;
use crate::cache::icons::IconSet;
use egui::{pos2, vec2, Color32, Key, Pos2, Rect, Sense, Shape, Stroke, Vec2};
use std::f32::consts::TAU;
use std::path::PathBuf;

/// Radius of the dome the wedges ride on.
pub const DOME: f32 = 178.;
const HUB: f32 = 44.;
const R_IN: f32 = 90.;
const R_OUT: f32 = 166.;
/// The fan starts just left of straight up and sweeps clockwise.
const START: f32 = -1.75;
const SWEEP: f32 = 3.95;
/// Parallel gap between neighbouring wedges.
const GAP: f32 = 5.;
const CALLOUT_H: f32 = 50.;

/// What the menu acts on. Lists reorder under an open menu, so it remembers
/// the item itself, not its row.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Target {
    App(String),
    Window(isize),
}

#[derive(PartialEq, Eq, Debug)]
pub enum RadialEvent {
    Open,
    Chose(Icon),
    /// Faded out; drop the menu.
    Gone,
}

pub struct Radial {
    pub target: Target,
    /// File whose artwork fills the hub.
    pub icon: Option<PathBuf>,
    at: Pos2,
    actions: Vec<Icon>,
    opened: Option<f64>,
    closing: Option<f64>,
    active: Option<usize>,
}

struct Callout {
    rect: Rect,
    /// Where its leader leaves the ring, bends, and lands.
    leader: [Pos2; 3],
}

impl Radial {
    /// `keyboard` menus start with their first action armed, so Enter does
    /// the obvious thing.
    pub fn new(
        target: Target,
        icon: Option<PathBuf>,
        at: Pos2,
        actions: Vec<Icon>,
        keyboard: bool,
    ) -> Self {
        Self {
            target,
            icon,
            at,
            actions,
            opened: None,
            closing: None,
            active: keyboard.then_some(0),
        }
    }

    fn step(&self) -> f32 {
        (SWEEP / self.actions.len().max(1) as f32).min(0.9)
    }

    /// Direction of the middle of wedge `i`.
    fn angle(&self, i: usize) -> f32 {
        START + self.step() * (i as f32 + 0.5)
    }

    /// Callouts around a ring centred on `c`, sized to their words.
    fn callouts(&self, ui: &egui::Ui, c: Pos2) -> Vec<Callout> {
        (0..self.actions.len())
            .map(|i| {
                let (label, key, _) = self.actions[i].details();
                let name = line(ui, label, font_bold(13.5), INK, 160.).size().x;
                let keys = line(ui, key, font_bold(10.5), INK, 120.).size().x + 14.;
                let blurb = line(ui, self.actions[i].blurb(), font(11.5), INK, 240.)
                    .size()
                    .x;
                let w = (28. + name + 8. + keys).max(blurb) + 26.;
                let dir = Vec2::angled(self.angle(i));
                let anchor = c + dir * (R_OUT - 9.);
                let elbow = c + dir * (DOME + 20.);
                if dir.x.abs() < 0.35 {
                    let up = dir.y.signum();
                    let rect = Rect::from_center_size(
                        pos2(elbow.x, elbow.y + up * (6. + CALLOUT_H * 0.5)),
                        vec2(w, CALLOUT_H),
                    );
                    Callout {
                        rect,
                        leader: [anchor, elbow, pos2(elbow.x, elbow.y + up * 6.)],
                    }
                } else {
                    let side = dir.x.signum();
                    let land = pos2(elbow.x + side * 14., elbow.y);
                    let rect = Rect::from_center_size(
                        pos2(land.x + side * w * 0.5, land.y),
                        vec2(w, CALLOUT_H),
                    );
                    Callout {
                        rect,
                        leader: [anchor, elbow, land],
                    }
                }
            })
            .collect()
    }

    pub fn show(&mut self, ctx: &egui::Context, hub: Option<&IconSet>) -> RadialEvent {
        let now = ctx.input(|i| i.time);
        let since = (now - *self.opened.get_or_insert(now)) as f32;
        let out = match self.closing {
            Some(t) => 1. - ((now - t) as f32 / 0.13).clamp(0., 1.),
            None => 1.,
        };
        if out <= 0. {
            return RadialEvent::Gone;
        }
        ctx.request_repaint();
        let n = self.actions.len();
        let screen = ctx.screen_rect();
        let tint = hub.map_or(neutral_tint(), |i| i.tint);
        let mut event = RadialEvent::Open;

        egui::Area::new(egui::Id::new("swivl_radial"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (_, scrim) = ui.allocate_exact_size(screen.size(), Sense::click());

                // --- Place the ring and its callouts so that everything fits.
                let room = screen.shrink(10.);
                let mut c = self.at;
                let mut callouts = self.callouts(ui, c);
                let ring = Rect::from_center_size(c, Vec2::splat(DOME * 2. + 12.));
                let bounds = callouts.iter().fold(ring, |b, k| b.union(k.rect));
                let full = bounds.width() <= room.width() && bounds.height() <= room.height();
                let fit = if full { bounds } else { ring };
                let shift = vec2(
                    (room.left() - fit.left()).max(0.) - (fit.right() - room.right()).max(0.),
                    (room.top() - fit.top()).max(0.) - (fit.bottom() - room.bottom()).max(0.),
                );
                c += shift;
                for k in &mut callouts {
                    k.rect = k.rect.translate(shift);
                    for q in &mut k.leader {
                        *q += shift;
                    }
                    if !full {
                        // Too tight for all of them: each stays on screen and
                        // only the armed one is shown.
                        let nudge = vec2(
                            (room.left() - k.rect.left()).max(0.)
                                - (k.rect.right() - room.right()).max(0.),
                            (room.top() - k.rect.top()).max(0.)
                                - (k.rect.bottom() - room.bottom()).max(0.),
                        );
                        k.rect = k.rect.translate(nudge);
                        k.leader[2] += nudge;
                    }
                }

                // --- What is the pointer on?
                let pointer = ui.input(|i| i.pointer.hover_pos());
                let over = pointer.and_then(|pos| {
                    let rel = pos - c;
                    let d = rel.length();
                    if (R_IN - 4. ..=DOME + 4.).contains(&d) {
                        let turn = (rel.angle() - START).rem_euclid(TAU);
                        if turn < self.step() * n as f32 {
                            return Some(((turn / self.step()) as usize).min(n - 1));
                        }
                    }
                    callouts
                        .iter()
                        .position(|k| k.rect.contains(pos))
                        .filter(|&i| full || self.active == Some(i))
                });
                if self.closing.is_none() {
                    if ui.input(|i| i.pointer.delta() != Vec2::ZERO) || over.is_some() {
                        self.active = over;
                    }
                    let step =
                        |from: Option<usize>, by: usize| Some((from.map_or(0, |a| a + by)) % n);
                    let (next, prev, enter, esc) = ui.input_mut(|i| {
                        (
                            i.consume_key(egui::Modifiers::NONE, Key::ArrowRight)
                                | i.consume_key(egui::Modifiers::NONE, Key::ArrowDown),
                            i.consume_key(egui::Modifiers::NONE, Key::ArrowLeft)
                                | i.consume_key(egui::Modifiers::NONE, Key::ArrowUp),
                            i.consume_key(egui::Modifiers::NONE, Key::Enter),
                            i.consume_key(egui::Modifiers::NONE, Key::Escape)
                                | i.consume_key(egui::Modifiers::NONE, Key::F4),
                        )
                    });
                    if next {
                        self.active = if self.active.is_none() {
                            Some(0)
                        } else {
                            step(self.active, 1)
                        };
                    }
                    if prev {
                        self.active = step(self.active, n - 1);
                    }
                    let chosen = if enter {
                        Some(self.active.unwrap_or(0))
                    } else if scrim.clicked() {
                        over
                    } else {
                        None
                    };
                    if let Some(i) = chosen {
                        event = RadialEvent::Chose(self.actions[i]);
                        self.active = Some(i);
                        self.closing = Some(now);
                    } else if esc || scrim.clicked() || scrim.secondary_clicked() {
                        self.closing = Some(now);
                    }
                }

                // --- Paint.
                let p = ui.painter();
                let dim = smoothstep(since / 0.18) * out;
                p.rect_filled(screen, 0., Color32::from_black_alpha((120. * dim) as u8));
                // The dome: a half sphere of glass standing over the card.
                let swell = ease_out_back(since / 0.3) * (0.9 + 0.1 * out);
                let dome = DOME * swell;
                paint_radial_glow(
                    p,
                    c + vec2(0., 14.),
                    dome * 1.5,
                    Color32::from_black_alpha((150. * dim) as u8),
                );
                paint_radial_glow(p, c, dome * 1.35, fade(tint, 0.2 * dim));
                paint_disc(
                    p,
                    c,
                    dome,
                    &[
                        (0., fade(mix(rgb(9, 13, 24), tint, 0.1), 0.86 * dim)),
                        (0.5, fade(mix(rgb(14, 20, 36), tint, 0.08), 0.74 * dim)),
                        (0.9, fade(rgb(34, 50, 82), 0.6 * dim)),
                        (1., fade(rgb(96, 156, 226), 0.62 * dim)),
                    ],
                );
                paint_ellipse_glow(
                    p,
                    c + vec2(-0.3, -0.52) * dome,
                    vec2(0.6, 0.3) * dome,
                    Color32::from_white_alpha((20. * dim) as u8),
                );
                let etch = Stroke::new(1.0_f32, Color32::from_white_alpha((13. * dim) as u8));
                for spoke in 0..12 {
                    let dir = Vec2::angled(spoke as f32 * TAU / 12.);
                    p.line_segment([c + dir * (HUB + 10.) * swell, c + dir * (dome - 3.)], etch);
                }
                p.circle_stroke(c, (R_IN - 9.) * swell, etch);
                p.circle_stroke(
                    c,
                    dome,
                    Stroke::new(
                        1.3_f32,
                        fade(mix(Color32::WHITE, accent_cyan(), 0.5), 0.5 * dim),
                    ),
                );

                for i in 0..n {
                    let (_, _, accent) = self.actions[i].details();
                    let bloom = ease_out_back((since - 0.028 * i as f32) / 0.26);
                    let seen = (bloom * 1.6).clamp(0., 1.) * out;
                    let hot = ctx.animate_bool_with_time(
                        ui.id().with(("wedge", i)),
                        self.active == Some(i),
                        0.09,
                    );
                    let push = 6. * hot - 10. * (1. - out);
                    let (r0, r1) = (
                        lerp(HUB + 6., R_IN, bloom) + push,
                        lerp(HUB + 20., R_OUT, bloom) + push,
                    );
                    let mid = self.angle(i) - 0.6 * (1. - bloom);
                    let half = self.step() * 0.5;
                    let gap = GAP * 0.5;
                    let arc = |r: f32, dy: f32| -> Vec<Pos2> {
                        let trim = (gap / r).min(0.9).asin();
                        let (a0, a1) = (mid - half + trim, mid + half - trim);
                        let steps = ((a1 - a0) / 0.07).ceil().max(2.) as usize;
                        (0..=steps)
                            .map(|s| {
                                c + Vec2::angled(lerp(a0, a1, s as f32 / steps as f32)) * r
                                    + vec2(0., dy)
                            })
                            .collect()
                    };
                    let heart = c + Vec2::angled(mid) * (r0 + r1) * 0.5;
                    if hot > 0.01 {
                        paint_radial_glow(p, heart, 78., fade(accent, 0.34 * hot * seen));
                    }
                    // The glass has thickness: a dark copy sits just below the face.
                    paint_wedge(
                        p,
                        &arc(r0, 3.5),
                        &arc(r1, 3.5),
                        fade(rgb(4, 6, 12), seen),
                        fade(rgb(4, 6, 12), seen),
                        Color32::TRANSPARENT,
                    );
                    paint_wedge(
                        p,
                        &arc(r0, 0.),
                        &arc(r1, 0.),
                        fade(mix(rgb(17, 23, 38), accent, 0.08 + 0.26 * hot), 0.96 * seen),
                        fade(mix(rgb(44, 56, 86), accent, 0.16 + 0.42 * hot), 0.96 * seen),
                        fade(
                            mix(Color32::from_white_alpha(80), accent, 0.45 + 0.55 * hot),
                            seen,
                        ),
                    );
                    let ink = fade(
                        mix(mix(accent, Color32::WHITE, 0.25), Color32::WHITE, hot),
                        seen,
                    );
                    self.actions[i].draw_scaled(p, heart - vec2(0., 10.), ink, 1.05 + 0.12 * hot);
                    let word = short_label(self.actions[i]);
                    let word = line(
                        ui,
                        word,
                        font_bold(12.5),
                        fade(Color32::WHITE, (0.82 + 0.18 * hot) * seen),
                        90.,
                    );
                    p.galley(heart + vec2(-word.size().x * 0.5, 7.), word, INK);
                }

                // The hub carries the item the menu is about.
                let grow = ease_out_back(since / 0.22) * out;
                let halo = mix(accent_cyan(), tint, 0.35);
                paint_radial_glow(p, c, HUB * grow * 1.9, fade(halo, 0.45 * out));
                p.circle_filled(c, HUB * grow, fade(mix(rgb(8, 11, 20), tint, 0.14), out));
                paint_radial_glow(p, c, HUB * grow, fade(tint, 0.3 * out));
                p.circle_stroke(c, HUB * grow, Stroke::new(5.0_f32, fade(halo, 0.3 * out)));
                p.circle_stroke(
                    c,
                    HUB * grow,
                    Stroke::new(2.2_f32, fade(mix(halo, Color32::WHITE, 0.45), out)),
                );
                if let Some(set) = hub {
                    let size = 46. * grow;
                    p.image(
                        set.large.id(),
                        Rect::from_center_size(c, Vec2::splat(size)),
                        Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                        Color32::from_white_alpha((255. * out) as u8),
                    );
                }

                for (i, k) in callouts.iter().enumerate() {
                    let (label, key, accent) = self.actions[i].details();
                    let hot = ctx.animate_bool_with_time(
                        ui.id().with(("wedge", i)),
                        self.active == Some(i),
                        0.09,
                    );
                    let mut seen = smoothstep((since - 0.16 - 0.03 * i as f32) / 0.18) * out;
                    if !full {
                        seen *= hot;
                    }
                    if seen <= 0.01 {
                        continue;
                    }
                    let away = (k.rect.center() - c).normalized() * 10. * (1. - seen);
                    let rect = k.rect.translate(away);
                    let wire = Stroke::new(
                        1.3_f32,
                        fade(mix(accent_cyan(), accent, hot), (0.45 + 0.5 * hot) * seen),
                    );
                    p.add(Shape::line(k.leader.to_vec(), wire));
                    p.circle_filled(
                        k.leader[0],
                        3.2,
                        fade(mix(accent_cyan(), Color32::WHITE, 0.4), seen),
                    );
                    paint_radial_glow(p, k.leader[0], 10., fade(accent_cyan(), 0.5 * seen));

                    let mut slab = Slab::new(
                        rect,
                        11.,
                        fade(mix(rgb(20, 26, 42), accent, 0.06 + 0.14 * hot), 0.95 * seen),
                    );
                    slab.rim_top = fade(
                        mix(Color32::from_white_alpha(64), accent, 0.2 + 0.7 * hot),
                        seen,
                    );
                    slab.rim_bottom = fade(accent, (0.12 + 0.4 * hot) * seen);
                    slab.edge = fade(rgb(4, 6, 12), seen);
                    slab.thickness = 3.;
                    slab.shadow = (14., 5., 0.45 * seen);
                    slab.glow = (hot > 0.01).then(|| fade(accent, 0.22 * hot * seen));
                    paint_slab(p, &slab);

                    let x = rect.left() + 13.;
                    let top = rect.top() + 16.;
                    self.actions[i].draw_scaled(
                        p,
                        pos2(x + 8., top),
                        fade(mix(accent, Color32::WHITE, 0.2), seen),
                        0.62,
                    );
                    let name = line(ui, label, font_bold(13.5), fade(Color32::WHITE, seen), 160.);
                    let name_w = name.size().x;
                    p.galley(pos2(x + 24., top - name.size().y * 0.5 - 0.5), name, INK);
                    paint_chip(ui, pos2(x + 24. + name_w + 8., top), key, accent, seen);
                    let blurb = line(
                        ui,
                        self.actions[i].blurb(),
                        font(11.5),
                        fade(mix(INK_DIM, INK, 0.3 * hot), seen),
                        rect.width() - 22.,
                    );
                    p.galley(pos2(x, rect.top() + 28.), blurb, INK_DIM);
                }
            });
        event
    }
}

/// The word inside a wedge; the callout beside it says the rest.
fn short_label(icon: Icon) -> &'static str {
    match icon {
        Icon::Pin => "Pin",
        Icon::Unpin => "Unpin",
        Icon::EditItem => "Edit",
        Icon::Alias => "Aliases",
        Icon::Hide => "Hide",
        Icon::Unhide => "Restore",
        Icon::Keep => "Keep",
        Icon::Remove => "Delete",
        Icon::Edit => "Rename",
        Icon::Dismiss => "Close",
        Icon::Send => "Send",
        other => other.details().0,
    }
}

/// An annular sector between two arcs: shaded from the inside out, with a rim.
fn paint_wedge(
    p: &egui::Painter,
    inner: &[Pos2],
    outer: &[Pos2],
    near: Color32,
    far: Color32,
    rim: Color32,
) {
    let mut mesh = egui::Mesh::default();
    for (a, b) in inner.iter().zip(outer) {
        mesh.colored_vertex(*a, near);
        mesh.colored_vertex(*b, far);
    }
    for i in 0..inner.len().min(outer.len()) as u32 - 1 {
        let k = i * 2;
        mesh.add_triangle(k, k + 1, k + 2);
        mesh.add_triangle(k + 1, k + 3, k + 2);
    }
    p.add(Shape::mesh(mesh));
    if rim != Color32::TRANSPARENT {
        let outline = outer.iter().chain(inner.iter().rev()).copied().collect();
        p.add(Shape::closed_line(outline, Stroke::new(1.2_f32, rim)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(
        ctx: &egui::Context,
        menu: &mut Radial,
        time: f64,
        events: Vec<egui::Event>,
    ) -> RadialEvent {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900., 700.))),
            time: Some(time),
            events,
            ..Default::default()
        };
        let mut event = RadialEvent::Open;
        let _ = ctx.run(input, |ctx| event = menu.show(ctx, None));
        event
    }

    fn menu(keyboard: bool) -> Radial {
        Radial::new(
            Target::App("a".into()),
            None,
            pos2(450., 350.),
            vec![Icon::Open, Icon::Pin, Icon::EditItem, Icon::Hide],
            keyboard,
        )
    }

    fn key(key: Key) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }
    }

    #[test]
    fn keyboard_walks_the_ring_and_enter_chooses() {
        let ctx = egui::Context::default();
        apply_swivl_theme(&ctx);
        let mut menu = menu(true);
        assert_eq!(frame(&ctx, &mut menu, 0., vec![]), RadialEvent::Open);
        assert_eq!(
            frame(&ctx, &mut menu, 0.1, vec![key(Key::ArrowRight)]),
            RadialEvent::Open
        );
        assert_eq!(
            frame(&ctx, &mut menu, 0.2, vec![key(Key::Enter)]),
            RadialEvent::Chose(Icon::Pin)
        );
        // It fades, then asks to be dropped.
        assert_eq!(frame(&ctx, &mut menu, 1., vec![]), RadialEvent::Gone);
    }

    #[test]
    fn clicking_a_wedge_chooses_it_and_clicking_away_closes() {
        let on_third = pos2(450., 350.) + Vec2::angled(menu(false).angle(2)) * 130.;
        // The side facing the card has no wedges: a click there closes too.
        for (pos, expected) in [
            (on_third, Some(Icon::EditItem)),
            (pos2(60., 60.), None),
            (pos2(450. - 130., 350.), None),
        ] {
            let ctx = egui::Context::default();
            apply_swivl_theme(&ctx);
            let mut menu = menu(false);
            let mut chose = None;
            for step in 0..6 {
                let mut events = vec![egui::Event::PointerMoved(pos)];
                if step == 3 || step == 4 {
                    events.push(egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: step == 3,
                        modifiers: Default::default(),
                    });
                }
                if let RadialEvent::Chose(icon) = frame(&ctx, &mut menu, step as f64 * 0.1, events)
                {
                    chose = Some(icon);
                }
            }
            assert_eq!(chose, expected, "{pos:?}");
            assert_eq!(frame(&ctx, &mut menu, 5., vec![]), RadialEvent::Gone);
        }
    }
}
