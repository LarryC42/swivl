//! The stage: one virtualized list, laid out six ways. The deck is a column
//! on a shallow curve; the drum, the lattice and the honeycomb wrap their
//! tiles around a cylinder that turns the selection to the front, the globe
//! wraps them both ways. The rest stream the list past a fixed focus: as
//! bubbles adrift, along a ribbon, around rings, or seated in tiers.
use super::theme::*;
use crate::model::Layout;
use egui::emath::TSTransform;
use egui::{pos2, vec2, Color32, Pos2, Rect, Sense, Shape, Stroke, Ui};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub const CARD_H: f32 = 54.0;
pub const HERO_EXTRA: f32 = 42.0;
pub const GAP: f32 = 7.0;
const PITCH: f32 = CARD_H + GAP;
const PAD_TOP: f32 = 10.0;
const PAD_BOTTOM: f32 = 14.0;
const SIDE: f32 = 12.0;
/// Radius a resting bubble is painted at; smaller ones are scaled down.
const BUBBLE: f32 = 52.0;
/// Space between octagons: just enough for the pegs to show their sides.
const OCTAGON_GAP: f32 = 6.0;
/// Height of every octagon; the one in focus is no taller, only longer.
const OCTAGON_H: f32 = 84.0;
/// Width a card on a ribbon, ring or tier is painted at before scaling.
const SEAT_W: f32 = 200.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TileShape {
    Bar,
    /// A card that is a patch of a curved surface.
    Patch,
    Octagon,
    Hexagon,
    Bubble,
}

/// Where one row sits this frame.
pub struct Slot {
    pub row: usize,
    /// Where the card paints itself. Away from the focus the list scales
    /// what was painted here down onto `hit`.
    pub rect: Rect,
    /// Where the card ends up on screen, and so where it is clicked.
    pub hit: Rect,
    /// 0 for a resting card, 1 for the fully focused hero.
    pub hero: f32,
    pub selected: bool,
    pub warp: Warp,
    /// 0 at the focus, 1 at the far edge of the stage.
    pub depth: f32,
    pub shape: TileShape,
}

/// How the list is to be staged this frame.
#[derive(Clone, Copy)]
pub struct Stage {
    pub layout: Layout,
    pub curvature: f32,
    /// Height kept free below the list.
    pub reserve: f32,
}

impl Stage {
    pub fn new(layout: Layout, curvature: f32) -> Self {
        Self {
            layout,
            curvature: curvature.clamp(0., 1.),
            reserve: 0.,
        }
    }
}

/// Seconds each card trails the one before it when the deck is dealt.
const STAGGER: f64 = 0.024;

#[derive(Default)]
pub struct FocusList {
    focus: f32,
    scroll: f32,
    target: f32,
    dealt_at: Option<f64>,
    layout: Option<Layout>,
    /// The selection and the one before it, with the blend between them.
    cur: usize,
    prev: usize,
    blend: f32,
    cols: usize,
    page: usize,
    /// How far the globe has turned to bring the selection to the front.
    pan: f32,
    /// The deck's rope swing: what was selected when it was last pushed,
    /// which way, and when.
    swung: usize,
    swing: f32,
    swing_at: f64,
    selected_rect: Option<Rect>,
}

struct Tile {
    slot: Slot,
    scale: f32,
    opacity: f32,
    /// How it is stood in space, when not flat to the screen.
    bend: Option<Bend>,
}

#[derive(Clone, Copy)]
enum Bend {
    /// Part way between two stands, and lifted by an offset.
    Blend(Stand, Stand, f32, egui::Vec2),
    /// Wrapped on a ball: `flat` is where it lies on the unrolled surface,
    /// measured from the point facing the viewer.
    Globe {
        centre: Pos2,
        radius: f32,
        flat: Rect,
    },
    /// Wrapped round a drum whose axis runs across the screen; `squeeze` is
    /// how much the far parts draw in.
    Drum {
        centre: Pos2,
        radius: f32,
        squeeze: f32,
        flat: Rect,
    },
}

/// Where a point of the unrolled surface lands on the drum.
fn on_drum(centre: Pos2, radius: f32, squeeze: f32, flat: Pos2) -> Pos2 {
    let turn = (flat.y / radius).clamp(-FRAC_PI_2, FRAC_PI_2);
    centre
        + vec2(
            flat.x * (1. - squeeze * (1. - turn.cos())),
            radius * turn.sin(),
        )
}

/// A way for a card to stand in the world. Each maps the card's own
/// coordinates, 0 to 1 across and down, to the screen.
#[derive(Clone, Copy)]
enum Stand {
    /// Flat to the screen.
    Flat(Rect),
    /// A flat panel seen in perspective.
    Panel(Panel),
    /// Curved along a ring on the floor, standing on it: centred at `angle`
    /// (0 is nearest the viewer) and reaching `sweep` round it.
    Arc {
        camera: Camera,
        radius: f32,
        angle: f32,
        sweep: f32,
        height: f32,
    },
    /// A frame of the film: part of the ribbon itself, from `from` to `to`
    /// along it, bending and twisting as the ribbon does.
    Strip {
        camera: Camera,
        a: f32,
        b: f32,
        from: f32,
        to: f32,
        height: f32,
    },
}

/// The perspective map from a unit square to four corners on screen.
#[derive(Clone, Copy)]
struct Panel {
    origin: egui::Vec2,
    across: egui::Vec2,
    down: egui::Vec2,
    g: f32,
    h: f32,
}

impl Panel {
    /// Corners clockwise from the top left.
    fn new([p0, p1, p2, p3]: [Pos2; 4]) -> Self {
        let (d1, d2, sum) = (p1 - p2, p3 - p2, p0 - p1 + (p2 - p3));
        let den = d1.x * d2.y - d2.x * d1.y;
        let (g, h) = if den.abs() < 1e-6 {
            (0., 0.)
        } else {
            (
                (sum.x * d2.y - d2.x * sum.y) / den,
                (d1.x * sum.y - sum.x * d1.y) / den,
            )
        };
        Self {
            origin: p0.to_vec2(),
            across: p1 - p0 + g * p1.to_vec2(),
            down: p3 - p0 + h * p3.to_vec2(),
            g,
            h,
        }
    }
}

impl Stand {
    /// Whether straight lines on the card come out bent.
    fn curved(&self) -> bool {
        matches!(self, Self::Arc { .. } | Self::Strip { .. })
    }

    fn at(&self, u: f32, v: f32) -> Pos2 {
        match *self {
            Self::Flat(rect) => rect.min + vec2(u, v) * rect.size(),
            Self::Panel(Panel {
                origin,
                across,
                down,
                g,
                h,
            }) => ((across * u + down * v + origin) / (g * u + h * v + 1.).max(0.05)).to_pos2(),
            Self::Arc {
                camera,
                radius,
                angle,
                sweep,
                height,
            } => {
                let turn = angle + (u - 0.5) * sweep;
                camera
                    .see([radius * turn.sin(), height * (1. - v), radius * turn.cos()])
                    .0
            }
            Self::Strip {
                camera,
                a,
                b,
                from,
                to,
                height,
            } => {
                // Nothing a frame paints strays far beyond its own length.
                let s = lerp(from, to, u.clamp(-0.04, 1.04));
                let v = v.clamp(-0.1, 1.1);
                camera
                    .see([a * s.sin(), height * (0.5 - v), b * (2. * s).sin()])
                    .0
            }
        }
    }
}

/// Where a point of the unrolled surface lands on the ball.
fn on_globe(centre: Pos2, radius: f32, flat: Pos2) -> Pos2 {
    let lon = (flat.x / radius).clamp(-FRAC_PI_2, FRAC_PI_2);
    let lat = (flat.y / radius).clamp(-FRAC_PI_2, FRAC_PI_2);
    // Seen from close by: what is nearer the eye is larger, so the
    // parallels bow out and the surface visibly swells toward the viewer.
    let near = GLOBE_EYE / (GLOBE_EYE + 1. - lat.cos() * lon.cos());
    centre + vec2(lon.sin() * lat.cos(), lat.sin()) * radius * near
}

/// How far the eye is from the globe, in radii.
const GLOBE_EYE: f32 = 2.5;
/// How near the eye a point must be to show: beyond is over the horizon.
const GLOBE_HORIZON: f32 = 1. / (GLOBE_EYE + 1.);
/// The ball's outline on screen, as a share of the radius its tiles use.
const GLOBE_OUTLINE: f32 = 0.745;

impl FocusList {
    /// Deal the cards in afresh: they rise into place one after another.
    pub fn deal(&mut self) {
        self.dealt_at = None;
    }

    /// Items moved by PageUp/PageDown.
    pub fn page(&self) -> usize {
        self.page.max(1)
    }

    /// Items across, so the arrow keys can move through a grid.
    pub fn cols(&self) -> usize {
        self.cols.max(1)
    }

    /// Where the selected card was last drawn.
    pub fn selected_rect(&self) -> Option<Rect> {
        self.selected_rect
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        stage: Stage,
        total: usize,
        selected: usize,
        mut reveal: bool,
        add_row: impl FnMut(&mut Ui, &Slot),
    ) {
        let size = (ui.available_size() - vec2(0., stage.reserve)).max(vec2(40., 40.));
        let (view, _) = ui.allocate_exact_size(size, Sense::hover());
        let snap = self.layout != Some(stage.layout);
        if snap {
            // Scroll means something different in each layout: start over.
            self.layout = Some(stage.layout);
            self.focus = selected as f32;
            self.cur = selected;
            self.prev = selected;
            self.target = 0.;
            reveal = true;
            self.deal();
        }
        self.selected_rect = None;
        match stage.layout {
            Layout::Deck => self.show_deck(ui, view, stage, total, selected, reveal, snap, add_row),
            Layout::Lattice => self.show_flow(ui, view, stage, total, selected, snap, add_row),
            Layout::Honeycomb => self.show_comb(ui, view, stage, total, selected, snap, add_row),
            Layout::Sphere => self.show_globe(ui, view, stage, total, selected, snap, add_row),
            layout if layout.streams() => {
                self.show_stream(ui, view, layout, total, selected, reveal, snap, add_row)
            }
            _ => self.show_drum(ui, view, stage, total, selected, reveal, snap, add_row),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn show_deck(
        &mut self,
        ui: &mut Ui,
        view: Rect,
        stage: Stage,
        total: usize,
        selected: usize,
        reveal: bool,
        snap: bool,
        mut add_row: impl FnMut(&mut Ui, &Slot),
    ) {
        self.cols = 1;
        self.page = (((view.height() - HERO_EXTRA) / PITCH) as usize).max(2) - 1;
        let dt = ui.input(|i| i.stable_dt).min(0.05);
        // A list longer than the stage has no ends: the last card is
        // followed by the first, and the swing runs on for ever. Rows are
        // then counted on past the ends, round and round.
        let lap = total.max(1) as f32;
        let period = lap * PITCH;
        let endless = total > 0 && period > view.height() + 2. * PITCH;
        if endless {
            let turns = (self.focus / lap).floor();
            self.focus -= turns * lap;
            self.scroll -= turns * period;
            self.target -= turns * period;
        }
        let goal = if endless {
            // The nearer way round.
            selected as f32 + lap * ((self.focus - selected as f32) / lap).round()
        } else {
            selected as f32
        };
        // Long jumps cut straight to the neighbourhood, then glide in.
        if (self.focus - goal).abs() > 4. {
            self.focus = goal + 4. * (self.focus - goal).signum();
        }
        self.focus += (goal - self.focus) * (1. - (-dt * 20.).exp());
        if (self.focus - goal).abs() < 0.002 {
            self.focus = goal;
        }

        let content_h = PAD_TOP + total as f32 * PITCH + HERO_EXTRA + PAD_BOTTOM;
        let max_scroll = (content_h - view.height()).max(0.);
        if reveal {
            // Keep the hero in view with a glimpse of the next card either side.
            let top = PAD_TOP + goal * PITCH;
            let peek = PITCH * 0.7;
            let lowest = top + CARD_H + HERO_EXTRA + peek - view.height();
            self.target = self
                .target
                .clamp(lowest.min(top - peek), (top - peek).max(lowest));
            if selected == 0 && !endless {
                self.target = 0.;
            }
        }
        let held = |at: f32| {
            if endless {
                at
            } else {
                at.clamp(0., max_scroll)
            }
        };
        if ui.rect_contains_pointer(view) {
            let wheel = ui.input(|i| i.smooth_scroll_delta.y);
            if wheel != 0. {
                self.target -= wheel;
                self.scroll = held(self.target);
            }
        }
        self.target = held(self.target);
        if snap {
            self.scroll = self.target;
        }
        self.scroll += (self.target - self.scroll) * (1. - (-dt * 22.).exp());
        if (self.scroll - self.target).abs() < 0.3 {
            self.scroll = self.target;
        }
        if self.focus != goal || self.scroll != self.target {
            ui.ctx().request_repaint();
        }

        let origin = view.top() - self.scroll;
        let focus = self.focus;
        let hero_of = |v: i64| smoothstep(1. - (v as f32 - focus).abs());
        // The swelling hero pushes everything after it down.
        let top_of = |v: i64| {
            let first = focus.floor() as i64;
            let pushed: f32 = (first..first + 2).filter(|&r| r < v).map(hero_of).sum();
            PAD_TOP + v as f32 * PITCH + HERO_EXTRA * pushed
        };
        let lo = focus.floor() as i64;
        let hi = if endless {
            lo + 1
        } else {
            (lo + 1).min(total as i64 - 1)
        };
        let center = |v: i64| origin + top_of(v) + (CARD_H + HERO_EXTRA * hero_of(v)) * 0.5;
        let focus_y =
            lerp(center(lo), center(hi), focus - lo as f32).clamp(view.top(), view.bottom());
        let warp = Warp {
            cx: view.center().x,
            focus_y,
            span: view.height().max(360.) * 0.95,
            k: 0.115 * stage.curvature / 0.75,
        };

        let now = ui.input(|i| i.time);
        // The cards are planks hung on two ropes. A move gives the swing a
        // push: it sways from its anchors above, the lower planks further
        // and a little behind the upper ones, and settles.
        if selected != self.swung {
            if !snap {
                self.swing = if selected > self.swung { 1. } else { -1. };
                self.swing_at = now;
            }
            self.swung = selected;
        }
        let since_push = (now - self.swing_at) as f32;
        let swinging = self.swing != 0. && since_push < 3.;
        if swinging {
            ui.ctx().request_repaint();
        }
        let push = if swinging {
            self.swing * (-since_push * 1.9).exp()
        } else {
            0.
        };
        let sway = |y: f32| {
            let down = ((y - view.top()) / view.height().max(1.)).clamp(-0.2, 1.2);
            push * 20. * (0.3 + down) * (since_push * 6.5 - down * 1.5).sin()
        };
        let inset = 30.;
        let rope_at = |side: f32, y: f32| {
            let x = if side < 0. {
                view.left() + SIDE + 11.
            } else {
                view.right() - SIDE - 17.
            };
            pos2(warp.x(x, y) + sway(y), y)
        };
        let rope_dark = rgb(58, 40, 24);
        let rope_light = rgb(206, 168, 112);
        let p = ui.painter().with_clip_rect(view);
        for side in [-1., 1.] {
            let line: Vec<Pos2> = (0..=48)
                .map(|i| {
                    rope_at(
                        side,
                        lerp(view.top() - 8., view.bottom() + 8., i as f32 / 48.),
                    )
                })
                .collect();
            p.add(Shape::line(
                line.clone(),
                Stroke::new(6.0_f32, fade(Color32::BLACK, 0.35)),
            ));
            p.add(Shape::line(line.clone(), Stroke::new(4.6_f32, rope_dark)));
            p.add(Shape::line(line, Stroke::new(3.0_f32, rope_light)));
            // The lay of the rope: strands wound round it.
            let twists = (view.height() / 5.) as usize;
            for i in 0..twists {
                let y = view.top() + (i as f32 + 0.5) * 5. - self.scroll.rem_euclid(5.);
                let at = rope_at(side, y);
                p.line_segment(
                    [at + vec2(-1.7, 1.6), at + vec2(1.7, -1.6)],
                    Stroke::new(1.0_f32, fade(rope_dark, 0.8)),
                );
            }
        }

        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(view));
        child.set_clip_rect(view.intersect(ui.clip_rect()));
        child.style_mut().interaction.selectable_labels = false;
        let mut first = ((self.scroll - PAD_TOP - HERO_EXTRA) / PITCH).floor() as i64;
        let mut last = first + (view.height() / PITCH) as i64 + 4;
        if !endless {
            (first, last) = (first.max(0), last.min(total as i64 - 1));
        }
        let chosen = goal.round() as i64;
        let mut ties = Vec::new();
        let since = now - *self.dealt_at.get_or_insert(now);
        let mut hero_slot = None;
        for v in first..=last {
            let row = v.rem_euclid(total.max(1) as i64) as usize;
            let hero = hero_of(v);
            let order = (v - first) as f64;
            let arrive = (((since - order * STAGGER) / 0.24).clamp(0., 1.)) as f32;
            let arrive = 1. - (1. - arrive).powi(3);
            if arrive < 1. {
                ui.ctx().request_repaint();
            }
            let top = origin + top_of(v) + 22. * (1. - arrive);
            if top > view.bottom() {
                break;
            }
            let high = CARD_H + HERO_EXTRA * hero;
            // Each plank swings with the rope where it is tied on.
            let swung = sway(top + high * 0.5);
            let rect = Rect::from_min_size(
                pos2(view.left() + SIDE + inset + swung, top),
                vec2(view.width() - SIDE * 2. - 6. - inset * 2., high),
            );
            ties.push(rect.center().y);
            let slot = Slot {
                row,
                rect,
                hit: rect,
                hero,
                selected: v == chosen,
                warp: Warp {
                    cx: warp.cx + swung,
                    ..warp
                },
                depth: warp.depth(rect.center().y),
                shape: TileShape::Bar,
            };
            if slot.rect.bottom() < view.top() {
                continue;
            }
            // The card nearest the viewer is painted last, over its neighbours' shadows.
            if v == chosen {
                self.selected_rect = Some(rect);
                hero_slot = Some((slot, arrive));
            } else {
                child.set_opacity(arrive);
                add_row(&mut child, &slot);
            }
        }
        if let Some((slot, arrive)) = hero_slot {
            child.set_opacity(arrive);
            add_row(&mut child, &slot);
        }

        // Every plank is lashed to both ropes: a knot on the rope and a
        // short tie to the plank's end.
        let p = ui.painter().with_clip_rect(view);
        for y in ties {
            for side in [-1., 1.] {
                let knot = rope_at(side, y);
                let reach = vec2(-side * 15., 0.);
                p.line_segment([knot, knot + reach], Stroke::new(3.6_f32, rope_dark));
                p.line_segment([knot, knot + reach], Stroke::new(2.0_f32, rope_light));
                p.circle_filled(knot, 5., rope_dark);
                p.circle_filled(knot, 3.8, rope_light);
                p.line_segment(
                    [knot + vec2(-2.4, 2.), knot + vec2(2.4, -2.)],
                    Stroke::new(1.0_f32, rope_dark),
                );
            }
        }

        // Cards dissolve into the dark at the edges of the stage.
        let shade = fade(bg_deep(), 0.85);
        if endless || self.scroll > 1. {
            let band = Rect::from_min_size(view.min, vec2(view.width(), 18.));
            paint_vertical_gradient(&p, band, shade, Color32::TRANSPARENT);
        }
        if endless || self.scroll < max_scroll - 1. {
            let band = Rect::from_min_max(pos2(view.left(), view.bottom() - 26.), view.max);
            paint_vertical_gradient(&p, band, Color32::TRANSPARENT, shade);
        }

        if endless {
            // Once round the list is once down the bar.
            let turn = (self.scroll / period).floor() * period;
            let at = (self.scroll - turn) / period;
            if let Some(t) = scrollbar(ui, view, view.height() / content_h, at) {
                self.target = turn + t * period;
                self.scroll = self.target;
            }
        } else if max_scroll > 0. {
            let at = self.scroll / max_scroll;
            if let Some(t) = scrollbar(ui, view, view.height() / content_h, at) {
                self.target = t * max_scroll;
                self.scroll = self.target;
            }
        }
    }

    /// The octagon grid: the selection never leaves the middle cell. The
    /// list runs through the grid like text, row after row, and moving the
    /// selection draws the whole of it through that cell, round the drum.
    #[allow(clippy::too_many_arguments)]
    fn show_flow(
        &mut self,
        ui: &mut Ui,
        view: Rect,
        stage: Stage,
        total: usize,
        selected: usize,
        snap: bool,
        mut add_row: impl FnMut(&mut Ui, &Slot),
    ) {
        let dt = ui.input(|i| i.stable_dt).min(0.05);
        // The drum lies across the stage, whole: room either side for its
        // end caps, and above and below so it is seen to turn away.
        let inner = view.shrink2(vec2(SIDE + 42., 0.));
        let cols = ((inner.width() / 172.) as usize).clamp(3, 9) | 1;
        let middle = (cols / 2) as i64;
        let edge = lerp(1.1, 1.5, stage.curvature);
        let radius = (view.height().max(120.) * 0.5 - 16.) / edge.sin();
        let limit = 1.5;
        // A drum keeps its width all the way round: only a slight draw-in,
        // from perspective, or it would read as a ball.
        let squeeze = 0.16 * stage.curvature;
        let pitch = OCTAGON_H + OCTAGON_GAP;
        let (cx, cy) = (view.center().x, view.center().y);
        let centre = pos2(cx, cy);
        // Enough rows to go round the drum, and the list joins end to start
        // once it is long enough to fill them.
        let reach = ((limit * radius / pitch).ceil() as i64).max(1);
        let lap = total.max(1) as i64;
        let endless = lap > (2 * reach + 3) * cols as i64;
        self.cols = 1;
        self.page = (cols * (reach as usize).max(2)).saturating_sub(cols);

        // Moving the selection turns the drum one row, the way it went, and
        // the new selection is simply there in the middle as it comes round.
        if selected != self.cur && !snap {
            let forward = if endless {
                (selected as i64 - self.cur as i64 + lap / 2).rem_euclid(lap) > lap / 2
            } else {
                selected > self.cur
            };
            self.scroll = if forward { pitch } else { -pitch };
        }
        self.cur = selected;
        self.focus = selected as f32;
        self.scroll *= (-dt * 11.).exp();
        if snap || self.scroll.abs() < 0.4 {
            self.scroll = 0.;
        } else {
            ui.ctx().request_repaint();
        }
        let spin = self.scroll;
        let whole = self.focus.round();
        // How far the flow has moved on toward the next place, -0.5 to 0.5.
        let slid = self.focus - whole;

        let now = ui.input(|i| i.time);
        let since = now - *self.dealt_at.get_or_insert(now);
        // The grid never moves. Places are numbered along the snake from the
        // one in focus, which lies across three cells in the middle of its
        // row; the rest of that row has a cell each side fewer.
        let plain = inner.width() / cols as f32;
        let beside = middle - 1;
        let place = |n: i64| -> (Pos2, f32, i64) {
            let (v, c, cells) = if n == 0 {
                (0, middle as f32, 3.)
            } else if n.abs() <= beside {
                (0, (middle + n + n.signum()) as f32, 1.)
            } else if n > 0 {
                let m = n - beside - 1;
                (1 + m / cols as i64, (m % cols as i64) as f32, 1.)
            } else {
                let m = -n - beside - 1;
                (
                    -1 - m / cols as i64,
                    (cols as i64 - 1 - m % cols as i64) as f32,
                    1.,
                )
            };
            (
                pos2(
                    inner.left() + (c + 0.5) * plain - cx,
                    v as f32 * pitch + spin,
                ),
                cells * plain - OCTAGON_GAP,
                v,
            )
        };
        let per_side = beside + (reach + 1) * cols as i64;
        // Whether the cell in column `c` of row `v` holds a tile.
        let filled = |(v, c): (i64, i64)| -> bool {
            let across = cols as i64;
            let n = if v == 0 {
                (c - middle - (c - middle).signum()).clamp(-beside, beside)
                    * i64::from((c - middle).abs() > 1)
            } else if v > 0 {
                beside + 1 + (v - 1) * across + c
            } else {
                -(beside + 1 + (-v - 1) * across + (across - 1 - c))
            };
            endless || (0..total as i64).contains(&(n + whole as i64))
        };

        // Glass cubes plug every gap where four cells meet, on the drum
        // with everything else; the long tile lies over the ones it spans.
        let p = ui.painter().with_clip_rect(view);
        paint_barrel(&p, centre, radius, inner.width() * 0.5 + 8., squeeze);
        let glass = mix(accent_cyan(), Color32::WHITE, 0.4);
        for v in -reach - 2..=reach + 1 {
            let a = (v as f32 + 0.5) * pitch + spin;
            let near = smoothstep((limit - (a / radius).abs()) / 0.3);
            if near <= 0.01 {
                continue;
            }
            for c in 1..cols {
                // A peg sits between four tiles: where the list runs out
                // and one of them is missing, so is the peg.
                let c = c as i64;
                if ![(v, c - 1), (v, c), (v + 1, c - 1), (v + 1, c)]
                    .into_iter()
                    .all(filled)
                {
                    continue;
                }
                let along = c as f32 * plain;
                let x = inner.left() + along - cx;
                let (half, deep) = (OCTAGON_H * 0.3 + OCTAGON_GAP * 0.5 - 2.5, 7.);
                let on = |dx: f32, dy: f32| on_drum(centre, radius, squeeze, pos2(x + dx, a + dy));
                let (n, e, s, w) = (on(0., -half), on(half, 0.), on(0., half), on(-half, 0.));
                let drop = on(0., half + deep) - s;
                let lift = -drop * 0.5;
                let (n, e, s, w) = (n + lift, e + lift, s + lift, w + lift);
                // Two sides of the cube show under its lit top.
                p.add(Shape::convex_polygon(
                    vec![w, s, s + drop, w + drop],
                    fade(mix(rgb(20, 34, 62), glass, 0.12), near * 0.95),
                    Stroke::NONE,
                ));
                p.add(Shape::convex_polygon(
                    vec![s, e, e + drop, s + drop],
                    fade(mix(rgb(12, 22, 44), glass, 0.06), near * 0.95),
                    Stroke::NONE,
                ));
                p.add(Shape::convex_polygon(
                    vec![n, e, s, w],
                    fade(mix(rgb(40, 62, 104), glass, 0.3), near * 0.92),
                    Stroke::new(1.0_f32, fade(glass, near * 0.55)),
                ));
                // A glint across the top, as on the tiles.
                let inset = |a: Pos2, b: Pos2| a + (b - a) * 0.22;
                let centre_top = n + (s - n) * 0.5;
                p.add(Shape::convex_polygon(
                    vec![
                        inset(n, centre_top),
                        inset(e, centre_top),
                        centre_top,
                        inset(w, centre_top),
                    ],
                    fade(Color32::WHITE, near * 0.1),
                    Stroke::NONE,
                ));
                p.line_segment(
                    [w, n],
                    Stroke::new(1.3_f32, fade(Color32::WHITE, near * 0.55)),
                );
            }
        }

        let (mut tiles, mut fliers) = (Vec::new(), Vec::new());
        for n in -per_side..=per_side {
            let item = n + whole as i64;
            let item = if endless { item.rem_euclid(lap) } else { item };
            if !(0..total as i64).contains(&item) {
                continue;
            }
            let item = item as usize;
            // The item is on its way between two places of the snake.
            let (from, part) = if slid > 0. {
                (n - 1, 1. - slid)
            } else {
                (n, -slid)
            };
            let ((a, wide_a, row_a), (b, wide_b, row_b)) = (place(from), place(from + 1));
            // Along a row it slides with its neighbours. Off the end of a
            // row it flies across the grid to the far end of the next.
            let flying = row_a != row_b && part > 0. && part < 1.;
            let part = if row_a != row_b {
                smoothstep(part)
            } else {
                part
            };
            let at = a + (b - a) * part;
            let t = smoothstep(1. - (n as f32 - slid).abs());
            let size = vec2(lerp(wide_a, wide_b, part), OCTAGON_H)
                * if flying {
                    1. + 0.1 * (part * PI).sin()
                } else {
                    1.
                };
            let theta = at.y / radius;
            if theta.abs() > limit {
                continue;
            }
            let arrive = (((since - n.abs() as f64 * STAGGER * 0.4) / 0.24).clamp(0., 1.)) as f32;
            let arrive = 1. - (1. - arrive).powi(3);
            if arrive < 1. {
                ui.ctx().request_repaint();
            }
            let flat = Rect::from_center_size(at, size);
            let hit = Rect::from_points(
                &[
                    flat.left_top(),
                    flat.right_top(),
                    flat.right_bottom(),
                    flat.left_bottom(),
                ]
                .map(|at| on_drum(centre, radius, squeeze, at)),
            );
            if hit.height() < 2. || !hit.intersects(view) {
                continue;
            }
            // What faces the viewer is drawn flat and crisp.
            let front = theta.abs() < 0.04;
            let hit = if front {
                flat.translate(centre.to_vec2())
            } else {
                hit
            };
            if item == selected {
                self.selected_rect = Some(hit);
            }
            if flying { &mut fliers } else { &mut tiles }.push(Tile {
                slot: Slot {
                    row: item,
                    rect: Rect::from_min_size(hit.min, size),
                    hit,
                    hero: t,
                    selected: item == selected,
                    warp: Warp::NONE,
                    depth: if flying {
                        0.
                    } else {
                        (theta.abs() / limit).min(1.)
                    },
                    shape: TileShape::Octagon,
                },
                scale: 1.,
                opacity: arrive * smoothstep((limit - theta.abs()) / 0.3),
                bend: (!front).then_some(Bend::Drum {
                    centre,
                    radius,
                    squeeze,
                    flat,
                }),
            });
        }
        // Fliers go last, so they pass over the grid.
        tiles.extend(fliers);
        paint_tiles(ui, view, tiles, &mut add_row);
    }

    /// The honeycomb: the selection is the cell in the dead centre, and the
    /// list winds through the comb from there, row after row. Moving the
    /// selection turns the drum and the new one is in the middle.
    #[allow(clippy::too_many_arguments)]
    fn show_comb(
        &mut self,
        ui: &mut Ui,
        view: Rect,
        stage: Stage,
        total: usize,
        selected: usize,
        snap: bool,
        mut add_row: impl FnMut(&mut Ui, &Slot),
    ) {
        let dt = ui.input(|i| i.stable_dt).min(0.05);
        let inner = view.shrink2(vec2(SIDE + 42., 0.));
        let cols = ((inner.width() / 118.) as usize).clamp(3, 15) | 1;
        let middle = (cols / 2) as i64;
        let wide = inner.width() / cols as f32;
        let tall = wide * 1.1547;
        let pitch = tall * 0.75;
        let edge = lerp(1.1, 1.5, stage.curvature);
        let radius = (view.height().max(120.) * 0.5 - 16.) / edge.sin();
        let limit = 1.5;
        let squeeze = 0.16 * stage.curvature;
        let (cx, cy) = (view.center().x, view.center().y);
        let centre = pos2(cx, cy);
        let reach = ((limit * radius / pitch).ceil() as i64).max(1) + 1;
        let lap = total.max(1) as i64;
        let endless = lap > (2 * reach + 1) * cols as i64;
        self.cols = 1;
        self.page = (cols * (reach as usize).max(3)).saturating_sub(2 * cols);

        // A move turns the drum one row, the way the selection went.
        if selected != self.cur && !snap {
            let forward = if endless {
                (selected as i64 - self.cur as i64 + lap / 2).rem_euclid(lap) > lap / 2
            } else {
                selected > self.cur
            };
            self.scroll = if forward { pitch } else { -pitch };
        }
        self.cur = selected;
        self.focus = selected as f32;
        self.scroll *= (-dt * 11.).exp();
        if snap || self.scroll.abs() < 0.4 {
            self.scroll = 0.;
        } else {
            ui.ctx().request_repaint();
        }
        let spin = self.scroll;

        let now = ui.input(|i| i.time);
        let since = now - *self.dealt_at.get_or_insert(now);
        let p = ui.painter().with_clip_rect(view);
        paint_barrel(&p, centre, radius, inner.width() * 0.5 + 8., squeeze);

        // Places along the comb, counted from the one in the middle: its
        // own row, then the rows below left to right and those above right
        // to left. Every other row sits half a cell along and is one short.
        let mut places: Vec<(i64, i64, f32)> = (0..cols as i64)
            .map(|c| (c - middle, 0, c as f32 + 0.5))
            .collect();
        let (mut after, mut before) = (middle, -middle);
        for v in 1..=reach {
            let odd = v % 2;
            let cells = cols as i64 - odd;
            for c in 0..cells {
                let x = c as f32 + 0.5 + 0.5 * odd as f32;
                after += 1;
                places.push((after, v, x));
                before -= 1;
                places.push((before, -v, cells as f32 + odd as f32 - x));
            }
        }
        // The one in the middle goes last, over its neighbours.
        places.sort_by_key(|(n, ..)| std::cmp::Reverse(n.abs()));

        let mut tiles = Vec::new();
        for (n, v, x) in places {
            let item = n + selected as i64;
            let item = if endless { item.rem_euclid(lap) } else { item };
            if !(0..total as i64).contains(&item) {
                continue;
            }
            let item = item as usize;
            let at = pos2(inner.left() + x * wide - cx, v as f32 * pitch + spin);
            let theta = at.y / radius;
            if theta.abs() > limit {
                continue;
            }
            let t = if n == 0 { 1. } else { 0. };
            // Every cell is part of the one surface: the one in focus is lit,
            // not lifted out of the comb.
            let size = vec2(wide - 5., tall - 5.);
            let arrive = (((since - n.abs() as f64 * STAGGER * 0.3) / 0.24).clamp(0., 1.)) as f32;
            let arrive = 1. - (1. - arrive).powi(3);
            if arrive < 1. {
                ui.ctx().request_repaint();
            }
            let flat = Rect::from_center_size(at, size);
            let hit = Rect::from_points(
                &[
                    flat.left_top(),
                    flat.right_top(),
                    flat.right_bottom(),
                    flat.left_bottom(),
                ]
                .map(|at| on_drum(centre, radius, squeeze, at)),
            );
            if hit.height() < 2. || !hit.intersects(view) {
                continue;
            }
            // What faces the viewer is drawn flat and crisp.
            let front = theta.abs() < 0.04;
            let hit = if front {
                flat.translate(centre.to_vec2())
            } else {
                hit
            };
            if item == selected {
                self.selected_rect = Some(hit);
            }
            tiles.push(Tile {
                slot: Slot {
                    row: item,
                    rect: Rect::from_min_size(hit.min, size),
                    // Rows overlap; each cell answers for its middle band.
                    hit: hit.shrink2(vec2(0., hit.height() * 0.125)),
                    hero: t,
                    selected: item == selected,
                    warp: Warp::NONE,
                    depth: (theta.abs() / limit).min(1.),
                    shape: TileShape::Hexagon,
                },
                scale: 1.,
                opacity: arrive * smoothstep((limit - theta.abs()) / 0.3),
                bend: (!front).then_some(Bend::Drum {
                    centre,
                    radius,
                    squeeze,
                    flat,
                }),
            });
        }
        paint_tiles(ui, view, tiles, &mut add_row);
    }

    /// The globe: tiles lie along its parallels, wrapped onto the ball, with
    /// the selection facing the viewer. Up and down turn it pole over pole,
    /// left and right spin it, and the list goes round without an end.
    #[allow(clippy::too_many_arguments)]
    fn show_globe(
        &mut self,
        ui: &mut Ui,
        view: Rect,
        _stage: Stage,
        total: usize,
        selected: usize,
        snap: bool,
        mut add_row: impl FnMut(&mut Ui, &Slot),
    ) {
        let dt = ui.input(|i| i.stable_dt).min(0.05);
        // The whole ball is in view, pole to pole.
        let ball = (view.height() * 0.5 - 8.).min(view.width() * 0.48).max(90.);
        // Tiles measure the surface in their own size where it faces the eye.
        let radius = ball / GLOBE_OUTLINE;
        let centre = view.center();
        // The near side is covered from horizon to horizon, both ways: an
        // odd number of parallels, and as many tiles along each.
        let horizon = GLOBE_HORIZON.acos();
        let span = 2. * horizon * radius;
        let odd = |n: f32| (n.round() as i64 - 1) / 2 * 2 + 1;
        let cols = odd(span / 160.).clamp(3, 9);
        let bands = odd(span / 84.).max(3);
        let (cell, pitch) = (span / cols as f32, span / bands as f32);
        let middle = cols / 2;
        let reach = bands / 2 + 2;
        let lap = total.max(1) as i64;
        let endless = lap > (2 * reach + 1) * cols;
        self.cols = cols as usize;
        self.page = (cols * (reach - 2).max(1)) as usize;

        // A move turns the ball: whole rows about its level axis, what is
        // left over about its poles.
        if selected != self.cur && !snap {
            let mut moved = selected as i64 - self.cur as i64;
            if endless {
                moved = (moved + lap / 2).rem_euclid(lap) - lap / 2;
            }
            let rows = (moved as f32 / cols as f32).round() as i64;
            let along = moved - rows * cols;
            self.scroll = (self.scroll + rows as f32 * pitch).clamp(-2.5 * pitch, 2.5 * pitch);
            self.pan = (self.pan + along as f32 * cell).clamp(-2.5 * cell, 2.5 * cell);
        }
        self.cur = selected;
        self.focus = selected as f32;
        let ease = (-dt * 10.).exp();
        self.scroll *= ease;
        self.pan *= ease;
        if snap || (self.scroll.abs() < 0.4 && self.pan.abs() < 0.4) {
            (self.scroll, self.pan) = (0., 0.);
        } else {
            ui.ctx().request_repaint();
        }
        let (tilt, spin) = (self.scroll, self.pan);

        // The ball itself, with an atmosphere around its limb.
        let p = ui.painter().with_clip_rect(view);
        paint_radial_glow(&p, centre, ball * 1.3, fade(accent_blue(), 0.3));
        paint_disc(
            &p,
            centre,
            ball + 4.,
            &[
                (0., rgb(20, 28, 48)),
                (0.6, rgb(12, 17, 31)),
                (0.93, rgb(5, 8, 16)),
                (1., mix(rgb(6, 9, 18), accent_cyan(), 0.4)),
            ],
        );
        p.circle_stroke(
            centre,
            ball + 4.,
            Stroke::new(1.5_f32, fade(accent_cyan(), 0.55)),
        );
        let nearness = |at: Pos2| (at.y / radius).cos() * (at.x / radius).cos();

        let now = ui.input(|i| i.time);
        let since = now - *self.dealt_at.get_or_insert(now);
        let mut tiles = Vec::new();
        for v in -reach..=reach {
            for c in -middle..=middle {
                let n = v * cols + c;
                let item = n + selected as i64;
                let item = if endless { item.rem_euclid(lap) } else { item };
                if !(0..total as i64).contains(&item) {
                    continue;
                }
                let item = item as usize;
                let t = if n == 0 { 1. } else { 0. };
                // A parallel is shorter the nearer the pole, but more of it
                // faces the eye: its tiles share out what shows.
                let lat = (v as f32 * pitch + tilt) / radius;
                if lat.abs() >= FRAC_PI_2 || lat.cos() <= GLOBE_HORIZON + 0.02 {
                    continue;
                }
                let wide = 2. * (GLOBE_HORIZON / lat.cos()).acos() * radius / cols as f32;
                let at = pos2((c as f32 + spin / cell) * wide, lat * radius);
                let facing = (nearness(at) - GLOBE_HORIZON) / (1. - GLOBE_HORIZON);
                if facing < 0.01 || at.x.abs() > radius * 1.5 {
                    continue;
                }
                let size = vec2(wide - 5., pitch - 5.);
                let flat = Rect::from_center_size(at, size);
                let hit = Rect::from_points(
                    &[
                        flat.left_top(),
                        flat.right_top(),
                        flat.right_bottom(),
                        flat.left_bottom(),
                        flat.center_top(),
                        flat.center_bottom(),
                        flat.left_center(),
                        flat.right_center(),
                    ]
                    .map(|at| on_globe(centre, radius, at)),
                );
                if hit.height() < 2. || hit.width() < 3. || !hit.intersects(view) {
                    continue;
                }
                let arrive =
                    (((since - n.abs() as f64 * STAGGER * 0.25) / 0.24).clamp(0., 1.)) as f32;
                let arrive = 1. - (1. - arrive).powi(3);
                if arrive < 1. {
                    ui.ctx().request_repaint();
                }
                if item == selected {
                    self.selected_rect = Some(hit);
                }
                tiles.push(Tile {
                    slot: Slot {
                        row: item,
                        rect: Rect::from_min_size(hit.min, size),
                        hit,
                        hero: t,
                        selected: item == selected,
                        warp: Warp::NONE,
                        depth: (1. - facing).clamp(0., 1.),
                        shape: TileShape::Patch,
                    },
                    scale: 1.,
                    opacity: arrive * smoothstep(facing / 0.05),
                    bend: Some(Bend::Globe {
                        centre,
                        radius,
                        flat,
                    }),
                });
            }
        }
        paint_tiles(ui, view, tiles, &mut add_row);
    }

    #[allow(clippy::too_many_arguments)]
    fn show_drum(
        &mut self,
        ui: &mut Ui,
        view: Rect,
        stage: Stage,
        total: usize,
        selected: usize,
        reveal: bool,
        snap: bool,
        mut add_row: impl FnMut(&mut Ui, &Slot),
    ) {
        let dt = ui.input(|i| i.stable_dt).min(0.05);
        if selected != self.cur {
            self.prev = self.cur;
            self.cur = selected;
            self.blend = 0.;
        }
        self.blend = (self.blend + dt / 0.18).min(1.);
        let e = if self.prev == self.cur {
            1.
        } else {
            smoothstep(self.blend)
        };
        let (cur, prev) = (self.cur, self.prev);
        let hero = |i: usize| {
            if i == cur {
                e
            } else if i == prev {
                1. - e
            } else {
                0.
            }
        };

        // --- The drum: content wraps around a cylinder facing the viewer.
        // The whole drum is in view, with room above and below it and
        // either side for its hoops.
        let layout = stage.layout;
        let edge = lerp(1.1, 1.5, stage.curvature);
        let radius = (view.height().max(120.) * 0.5 - 18.) / edge.sin();
        let limit = 1.5;

        // --- The grid, in flat content space.
        let inner = view.shrink2(vec2(SIDE + 42., 0.));
        let (cols, cell_w, tile_h, pitch, grow) =
            (1, inner.width() - 6., CARD_H, PITCH, HERO_EXTRA);
        let rows = total.div_ceil(cols);
        let (cur_row, prev_row) = (cur / cols, prev / cols);
        let row_weight = |r: usize| {
            if r == cur_row && r == prev_row {
                1.
            } else if r == cur_row {
                e
            } else if r == prev_row {
                1. - e
            } else {
                0.
            }
        };
        let row_top = |r: usize| {
            let mut pushed = 0.;
            if cur_row < r {
                pushed += row_weight(cur_row);
            }
            if prev_row < r && prev_row != cur_row {
                pushed += row_weight(prev_row);
            }
            r as f32 * pitch + grow * pushed
        };

        // --- Scroll: the content height that faces the viewer.
        let lo = tile_h * 0.5;
        let hi = (rows.saturating_sub(1)) as f32 * pitch + tile_h * 0.5 + grow;
        // A drum with enough on it to go all the way round has no ends: the
        // list joins up and it turns for ever.
        let period = rows as f32 * pitch + grow;
        let endless = layout.wraps() && period > 2.6 * limit * radius + 2. * pitch;
        if reveal {
            self.target = (selected / cols) as f32 * pitch + (tile_h + grow) * 0.5;
            if endless {
                // Go the short way round.
                self.target += period * ((self.scroll - self.target) / period).round();
            }
        }
        if ui.rect_contains_pointer(view) {
            let wheel = ui.input(|i| i.smooth_scroll_delta.y);
            if wheel != 0. {
                self.target -= wheel;
                self.scroll = if endless {
                    self.target
                } else {
                    self.target.clamp(lo, hi)
                };
            }
        }
        if endless {
            let turns = (self.scroll / period).floor() * period;
            self.scroll -= turns;
            self.target -= turns;
        } else {
            self.target = self.target.clamp(lo, hi);
        }
        if snap {
            self.scroll = self.target;
        }
        self.scroll += (self.target - self.scroll) * (1. - (-dt * 16.).exp());
        if (self.scroll - self.target).abs() < 0.3 {
            self.scroll = self.target;
        }
        if self.blend < 1. || self.scroll != self.target {
            ui.ctx().request_repaint();
        }

        let squeeze = 0.16 * stage.curvature;
        let (cx, cy) = (view.center().x, view.center().y);
        let scroll = self.scroll;
        let project = |a: f32| cy + radius * (a / radius).clamp(-FRAC_PI_2, FRAC_PI_2).sin();
        let narrow = |theta: f32| 1. - squeeze * (1. - theta.cos());
        self.cols = cols;
        self.page = (((2. * edge * radius - grow) / pitch) as usize)
            .max(2)
            .saturating_sub(1)
            * cols;

        let reach = limit * radius;
        // Rows are counted round and round an endless drum.
        let (mut first, mut last) = (
            ((scroll - reach - tile_h - grow) / pitch).floor() as i64,
            ((scroll + reach) / pitch).ceil() as i64,
        );
        if !endless {
            (first, last) = (first.max(0), last.min(rows as i64 - 1));
        }
        let lap = rows.max(1) as i64;
        let row_of = |v: i64| v.rem_euclid(lap) as usize;
        let row_top = |v: i64| row_top(row_of(v)) + period * v.div_euclid(lap) as f32;
        let now = ui.input(|i| i.time);
        let since = now - *self.dealt_at.get_or_insert(now);

        let p = ui.painter().with_clip_rect(view);
        paint_barrel(&p, pos2(cx, cy), radius, inner.width() * 0.5 + 8., squeeze);

        let mut tiles = Vec::new();
        let mut order = 0.;
        for v in first..=last {
            if rows == 0 {
                break;
            }
            let top = row_top(v);
            let r = row_of(v);
            let row_h = tile_h + grow * row_weight(r);
            let in_row = cols.min(total - r * cols);
            for c in 0..in_row {
                let i = r * cols + c;
                let t = hero(i);
                // Natural size and place of this tile on the flat grid.
                let (x0, w, h, shape) = (inner.left(), cell_w, tile_h + grow * t, TileShape::Bar);
                let a0 = top + (row_h - h) * 0.5 - scroll;
                let a1 = a0 + h;
                let theta = (a0 + a1) * 0.5 / radius;
                if theta.abs() > limit {
                    continue;
                }
                let arrive = (((since - order * STAGGER * 0.5) / 0.24).clamp(0., 1.)) as f32;
                let arrive = 1. - (1. - arrive).powi(3);
                order += 1.;
                if arrive < 1. {
                    ui.ctx().request_repaint();
                }
                let (mut y0, mut y1) = (project(a0), project(a1));
                if y1 - y0 < 2. {
                    continue;
                }
                let mut scale = (y1 - y0) / h;
                if scale > 0.97 {
                    // Close enough to the front to be drawn at full size, crisp.
                    let mid = (y0 + y1) * 0.5;
                    (y0, y1, scale) = (mid - h * 0.5, mid + h * 0.5, 1.);
                }
                let f = narrow(theta);
                let mut bend = None;
                let (vx, vw) = (cx + (x0 - cx) * f, w * f);
                if scale < 1. {
                    // Away from the front the card really curves round the drum.
                    let flat = Rect::from_min_size(pos2(x0 - cx, a0), vec2(w, h));
                    bend = Some(Bend::Drum {
                        centre: pos2(cx, cy),
                        radius,
                        squeeze,
                        flat,
                    });
                }
                let lift = 22. * (1. - arrive) * scale;
                let hit = Rect::from_min_max(pos2(vx, y0 + lift), pos2(vx + vw, y1 + lift));
                if i == selected {
                    self.selected_rect = Some(hit);
                }
                tiles.push(Tile {
                    slot: Slot {
                        row: i,
                        rect: Rect::from_min_size(
                            hit.min,
                            if bend.is_some() {
                                vec2(w, h)
                            } else {
                                vec2(vw / scale, h)
                            },
                        ),
                        hit,
                        hero: t,
                        selected: i == selected,
                        warp: Warp::NONE,
                        depth: (theta.abs() / limit).min(1.),
                        shape,
                    },
                    scale,
                    opacity: arrive * smoothstep((limit - theta.abs()) / 0.3),
                    bend,
                });
            }
        }
        paint_tiles(ui, view, tiles, &mut add_row);

        if hi > lo && rows > 1 {
            let shown = (2. * edge * radius / pitch / rows as f32).min(1.);
            if let Some(t) = scrollbar(ui, view, shown, (scroll - lo) / (hi - lo)) {
                self.target = lerp(lo, hi, t);
                self.scroll = self.target;
            }
        }
    }
}

/// Where a bubble rests when it is some places from the focus.
#[derive(Clone, Copy)]
struct Spot {
    /// Offset from the middle of the stage.
    at: egui::Vec2,
    /// Width on screen.
    width: f32,
    /// Scale of what is painted on it; 1 at the focus.
    k: f32,
    depth: f32,
}

/// Places shown either side of the focus.
fn stream_reach(layout: Layout) -> i32 {
    match layout {
        Layout::Bubbles => 18,
        Layout::Infinity => 9,
        Layout::Orbit => 30,
        _ => 40,
    }
}

/// Rings of places either side, each filled from its middle outward:
/// which ring place `k` falls on, and how far along it from 0 to 1.
fn ringed(k: usize, sizes: [usize; 3]) -> (usize, f32) {
    let mut left = k.saturating_sub(1);
    for (ring, &n) in sizes.iter().enumerate() {
        if left < n || ring == 2 {
            let m = left.min(n - 1);
            let at = if m % 2 == 0 {
                n / 2 + m / 2
            } else {
                n / 2 - m.div_ceil(2)
            };
            return (ring, (at as f32 + 0.5) / n as f32);
        }
        left -= n;
    }
    (2, 0.5)
}

fn bubble_spot(d: i32, item: usize, view: Rect) -> Spot {
    let big = (view.height() * 0.37)
        .min(view.width() * 0.25)
        .clamp(70., 200.);
    if d == 0 {
        return Spot {
            at: egui::Vec2::ZERO,
            width: 2. * big,
            k: 1.,
            depth: 0.,
        };
    }
    let (ring, along) = ringed(d.unsigned_abs() as usize, [4, 6, 8]);
    let angle = lerp(-1.22, 1.22, along);
    let (jr, js) = (hash01(item as u32 * 2 + 11), hash01(item as u32 * 2 + 12));
    let reach = 0.94 + 0.12 * jr;
    let ex = (big + 78. + ring as f32 * 118.) * reach;
    let ey = (big * 0.7 + 96. + ring as f32 * 100.) * reach;
    let r = [52., 42., 33.][ring] * (0.86 + 0.28 * js);
    Spot {
        at: vec2(d.signum() as f32 * ex * angle.cos(), ey * angle.sin()),
        width: 2. * r,
        k: (r / BUBBLE).min(1.),
        depth: 0.25 + 0.2 * ring as f32,
    }
}

/// A camera in front of the stage, looking down on it. The world has x to
/// the right, y up and z toward the viewer, in pixels where it meets the
/// stage floor at the camera's aim.
#[derive(Clone, Copy)]
struct Camera {
    /// Where the world's origin lands on screen.
    aim: Pos2,
    pitch: f32,
    distance: f32,
    zoom: f32,
}

impl Camera {
    /// A point on screen, and how near it is (positive toward the viewer).
    fn see(&self, [x, y, z]: [f32; 3]) -> (Pos2, f32) {
        let (sin, cos) = self.pitch.sin_cos();
        let near = z * cos + y * sin;
        let grow = self.zoom * self.distance / (self.distance - near).max(self.distance * 0.25);
        (self.aim + vec2(x, z * sin - y * cos) * grow, near)
    }
}

/// An upright card somewhere in the world: its middle, and which way its
/// width runs across the floor.
#[derive(Clone, Copy)]
struct Seat {
    middle: [f32; 3],
    along: egui::Vec2,
    size: egui::Vec2,
}

/// Size of a seated card in the world.
const SEAT: egui::Vec2 = vec2(SEAT_W * 0.78, CARD_H * 0.78);

impl Seat {
    /// A card whose width follows `tangent`, eased toward facing the viewer
    /// by `face` so it never turns edge-on or reads backwards.
    fn new(middle: [f32; 3], tangent: egui::Vec2, face: f32) -> Self {
        let tangent = tangent.normalized() * if tangent.x < 0. { -1. } else { 1. };
        Self {
            middle,
            along: (tangent + vec2(face, 0.)).normalized(),
            size: SEAT,
        }
    }

    /// Its corners on screen, clockwise from the top left, and its nearness.
    fn corners(&self, camera: &Camera) -> ([Pos2; 4], f32) {
        let [x, y, z] = self.middle;
        let half = self.along * self.size.x * 0.5;
        let up = self.size.y * 0.5;
        let corner = |side: f32, lift: f32| {
            camera
                .see([x + side * half.x, y + lift, z + side * half.y])
                .0
        };
        (
            [
                corner(-1., up),
                corner(1., up),
                corner(1., -up),
                corner(-1., -up),
            ],
            camera.see(self.middle).1,
        )
    }
}

/// The set a perspective layout plays on.
struct Scene {
    camera: Camera,
    /// Where the card in focus lies, flat to the screen.
    hero: Rect,
    /// World size of the set, for telling near from far.
    span: f32,
    a: f32,
    b: f32,
    /// Length of film from the crossing to each point of a loop.
    film: Vec<f32>,
    /// The stands: tier and turn of each seat on one side, nearest first.
    benches: Vec<(usize, f32, f32)>,
}

/// Cards a side on each ring, from the inner one out.
/// The sliver between neighbouring tiles on a ring of the dial.
const DIAL_GAP: f32 = 7.;
/// Tiers with seats, tiers drawn (they climb out of sight), and half the
/// width of the stairway up the middle.
const TIERS: usize = 5;
const TIERS_DRAWN: usize = TIERS;
/// How far back on its terrace a seat stands, front edge to back wall.
const SEAT_BACK: f32 = 0.8;
/// Where on a terrace a flight of stairs sets off, front edge to back.
const STAIR_FOOT: f32 = 0.62;
const AISLE: f32 = 30.;
/// Where the side stairways climb, and where the stands end, as turns
/// round the stage from straight ahead.
const SIDE_STAIRS: f32 = 0.95;
const STANDS_END: f32 = 1.62;
/// Size of a seat in the stands.
const BENCH: egui::Vec2 = vec2(SEAT.x * 0.84, SEAT.y * 0.84);

/// Steps the film's length is measured in.
const FILM_STEPS: usize = 240;
/// Height of a frame of film, and of the film with its perforated edges.
const FRAME_H: f32 = 50.;
const FILM_H: f32 = FRAME_H + 26.;

impl Scene {
    /// How far round a loop (0 to PI) the film has run `length`.
    fn along_film(&self, length: f32) -> f32 {
        let at = self
            .film
            .partition_point(|&l| l < length)
            .clamp(1, FILM_STEPS);
        let (l0, l1) = (self.film[at - 1], self.film[at]);
        (at as f32 - 1. + ((length - l0) / (l1 - l0).max(0.001)).clamp(0., 1.)) * PI
            / FILM_STEPS as f32
    }

    /// Width of a frame, its picture and the gap: the loop is cut into
    /// equal frames beyond the stretch the card in focus covers.
    fn frame(&self) -> (f32, f32) {
        // Frame follows frame all the way round each loop, with half of
        // one at the crossing, under the card in focus.
        let total = *self.film.last().unwrap_or(&1.);
        let frame = total / (stream_reach(Layout::Infinity) as f32 + 0.5);
        (frame * 0.5, frame)
    }

    fn new(layout: Layout, view: Rect) -> Self {
        let c = view.center();
        let hero_h = CARD_H + HERO_EXTRA;
        match layout {
            Layout::Infinity => {
                // The ribbon: `a` wide each way, `b` deep.
                let a = (view.width() * 0.43).min(580.);
                let b = (a * 0.7).min(view.height() * 0.74);
                let hero = (a * 0.95).clamp(240., 440.);
                let mut film = vec![0.; FILM_STEPS + 1];
                let path = |s: f32| vec2(a * s.sin(), b * (2. * s).sin());
                for i in 1..=FILM_STEPS {
                    let step = PI / FILM_STEPS as f32;
                    film[i] = film[i - 1]
                        + (path(i as f32 * step) - path((i - 1) as f32 * step)).length();
                }
                Self {
                    camera: Camera {
                        aim: c + vec2(0., 4.),
                        pitch: 0.52,
                        distance: a * 3.,
                        zoom: 1.,
                    },
                    hero: Rect::from_center_size(c, vec2(hero, hero_h)),
                    span: b,
                    a,
                    b,
                    film,
                    benches: Vec::new(),
                }
            }
            Layout::Orbit => {
                // `b` is the outer ring, `a` the inner.
                let b = (view.width() * 0.5 - 74.)
                    .min((view.height() * 0.5 - 30.) / 0.66)
                    .max(150.);
                let a = b * 0.52;
                let hero = (2. * (a - 80.)).clamp(236., 460.);
                Self {
                    camera: Camera {
                        aim: c - vec2(0., 12.),
                        pitch: 0.46,
                        distance: b * 3.2,
                        zoom: 1.,
                    },
                    hero: Rect::from_center_size(c - vec2(0., 30.), vec2(hero, hero_h)),
                    span: b,
                    a,
                    b,
                    film: Vec::new(),
                    benches: Vec::new(),
                }
            }
            _ => {
                // `a` is the first tier's radius, `b` the step between tiers.
                // The whole house, all five tiers and its crown, always fits
                // the height; it grows and shrinks with the window.
                let zoom = ((view.height() - 64.) / 650.)
                    .min((view.width() * 0.5 - 8.) / 600.)
                    .clamp(0.3, 2.2);
                let hero = (view.width() * 0.5).clamp(220., 440.);
                let stage = pos2(c.x, view.bottom() - 26. - hero_h * 0.5);
                Self {
                    camera: Camera {
                        aim: stage + vec2(0., 34.),
                        pitch: 0.5,
                        distance: 2600.,
                        zoom,
                    },
                    hero: Rect::from_center_size(stage, vec2(hero, hero_h)),
                    span: 520.,
                    a: 236.,
                    b: 92.,
                    film: Vec::new(),
                    benches: {
                        // Each tier seats as many as fit between its stairways.
                        let mut benches = Vec::new();
                        for tier in 0..TIERS {
                            let radius = 236. + 92. * (tier as f32 + SEAT_BACK);
                            let clear = (AISLE + 8.) / radius;
                            for (from, to) in [
                                (clear, SIDE_STAIRS - clear),
                                (SIDE_STAIRS + clear, STANDS_END),
                            ] {
                                // Seats share out the whole run between
                                // stairways, so no stretch is left bare.
                                let run = (to - from) * radius;
                                let fit = ((run / (BENCH.x + 10.)).round() as usize).max(1);
                                let wide = (run / fit as f32 - 10.).min(BENCH.x * 1.5);
                                benches.extend((0..fit).map(|n| {
                                    (tier, lerp(from, to, (n as f32 + 0.5) / fit as f32), wide)
                                }));
                            }
                        }
                        benches
                    },
                }
            }
        }
    }

    /// The ribbon's path across the floor, from -PI through the crossing to PI.
    fn ribbon(&self, s: f32) -> egui::Vec2 {
        vec2(self.a * s.sin(), self.b * (2. * s).sin())
    }

    fn ring(&self, ring: usize) -> f32 {
        lerp(self.a, self.b, ring as f32 * 0.5)
    }

    /// Radius and floor height of tier `j`.
    fn tier(&self, j: usize) -> (f32, f32) {
        (self.a + self.b * j as f32, 44. + 80. * j as f32)
    }

    /// Tiles on each half of ring `ring` of the dial: as many as fill it.
    fn dial_seats(&self, ring: usize) -> usize {
        ((PI * self.ring(ring) / (SEAT.x + DIAL_GAP)).round() as usize).max(2)
    }

    /// Places shown either side of the focus.
    fn reach(&self, layout: Layout) -> i64 {
        if layout == Layout::Orbit {
            (0..3).map(|ring| self.dial_seats(ring) as i64).sum()
        } else if self.benches.is_empty() {
            stream_reach(layout) as i64
        } else {
            self.benches.len() as i64
        }
    }

    /// The seat `d` places from the focus (never 0).
    fn seat(&self, layout: Layout, d: i32) -> Seat {
        let side = d.signum() as f32;
        let k = d.unsigned_abs() as usize;
        match layout {
            Layout::Infinity => {
                // Frames of film, one after another round each loop.
                let (clear, frame) = self.frame();
                let s = side * self.along_film(clear + (k as f32 - 0.5) * frame);
                let at = self.ribbon(s);
                let tangent = vec2(self.a * s.cos(), 2. * self.b * (2. * s).cos());
                let mut seat = Seat::new([at.x, 0., at.y], tangent, 0.);
                seat.size = vec2(frame - 7., FRAME_H);
                seat
            }
            _ => {
                let (row, turn, wide) = self.benches[(k - 1).min(self.benches.len() - 1)];
                // Seats stand at the back of their terrace, against the wall.
                let (radius, floor) = self.tier(row);
                let radius = radius + self.b * SEAT_BACK;
                // Seats curve round the stage and face it.
                let mut seat = Seat::new(
                    [
                        side * radius * turn.sin(),
                        floor + BENCH.y * 0.5,
                        -radius * turn.cos(),
                    ],
                    vec2(turn.cos(), side * turn.sin()),
                    0.,
                );
                seat.size = vec2(wide, BENCH.y);
                seat
            }
        }
    }

    /// A tile on its way from seat `d` to seat `d + 1` of the stands, `part`
    /// of the way there. Between tiers it goes by the nearest stairway.
    fn walk(&self, d: i32, part: f32) -> (Stand, f32) {
        let side = if d < 0 { -1. } else { 1. };
        let bench = |d: i32| {
            let k = d.unsigned_abs() as usize;
            self.benches[(k - 1).min(self.benches.len() - 1)]
        };
        let ((row_a, turn_a, wide_a), (row_b, turn_b, wide_b)) = (bench(d), bench(d + 1));
        let place = |row: usize| {
            let (radius, floor) = self.tier(row);
            (radius + self.b * SEAT_BACK, floor)
        };
        let ((r_a, y_a), (r_b, y_b)) = (place(row_a), place(row_b));
        let (turn, radius, floor) = if row_a == row_b {
            (lerp(turn_a, turn_b, part), r_a, y_a)
        } else {
            // To the stairway, up or down it, and along to the seat.
            let stairs = if (turn_a + turn_b) * 0.5 > SIDE_STAIRS * 0.5 {
                SIDE_STAIRS
            } else {
                0.
            };
            let (to_stairs, on_stairs) = (0.32, 0.68);
            if part < to_stairs {
                (lerp(turn_a, stairs, smoothstep(part / to_stairs)), r_a, y_a)
            } else if part < on_stairs {
                let climb = (part - to_stairs) / (on_stairs - to_stairs);
                (stairs, lerp(r_a, r_b, climb), lerp(y_a, y_b, climb))
            } else {
                let along = smoothstep((part - on_stairs) / (1. - on_stairs));
                (lerp(stairs, turn_b, along), r_b, y_b)
            }
        };
        let mut seat = Seat::new(
            [
                side * radius * turn.sin(),
                floor + BENCH.y * 0.5,
                -radius * turn.cos(),
            ],
            vec2(turn.cos(), side * turn.sin()),
            0.,
        );
        seat.size = vec2(lerp(wide_a, wide_b, part), BENCH.y);
        let (corners, near) = seat.corners(&self.camera);
        (Stand::Panel(Panel::new(corners)), near)
    }

    /// How the item `d` places from the focus stands, and how near it is.
    fn stand(&self, layout: Layout, d: i32) -> (Stand, f32) {
        if d == 0 {
            return (Stand::Flat(self.hero), self.span);
        }
        if layout == Layout::Orbit {
            // Ring after ring, each filled from the front round to the back
            // and all the way round, with only a sliver between tiles.
            let (mut ring, mut at) = (0, d.unsigned_abs() as usize - 1);
            while ring < 2 && at >= self.dial_seats(ring) {
                at -= self.dial_seats(ring);
                ring += 1;
            }
            let seats = self.dial_seats(ring);
            let angle = d.signum() as f32 * PI * (at.min(seats - 1) as f32 + 0.5) / seats as f32;
            let radius = self.ring(ring);
            // The card curves with its ring; round the back it is seen from
            // inside the curve, so it still reads left to right.
            let sweep =
                (PI / seats as f32 - DIAL_GAP / radius) * if angle.cos() < 0. { -1. } else { 1. };
            let camera = self.camera;
            let near = camera
                .see([radius * angle.sin(), 0., radius * angle.cos()])
                .1;
            return (
                Stand::Arc {
                    camera,
                    radius,
                    angle,
                    sweep,
                    height: SEAT.y * 0.86,
                },
                near,
            );
        }
        if layout == Layout::Infinity {
            // A frame is a length of the film, not a card set against it.
            let (clear, frame) = self.frame();
            let side = d.signum() as f32;
            let middle = clear + (d.unsigned_abs() as f32 - 0.5) * frame;
            let end = |along: f32| side * self.along_film(middle + along * (frame - 3.));
            let (mut from, mut to) = (end(-0.5), end(0.5));
            let see = |s: f32| {
                let at = self.ribbon(s);
                self.camera.see([at.x, 0., at.y])
            };
            // Round the back the film is seen through, from behind: the
            // frame still reads left to right.
            if see(from).0.x > see(to).0.x {
                (from, to) = (to, from);
            }
            return (
                Stand::Strip {
                    camera: self.camera,
                    a: self.a,
                    b: self.b,
                    from,
                    to,
                    height: FRAME_H,
                },
                see((from + to) * 0.5).1,
            );
        }
        let (corners, near) = self.seat(layout, d).corners(&self.camera);
        (Stand::Panel(Panel::new(corners)), near)
    }

    /// A strip of glass standing on the floor along `path`, from `low` to
    /// `high`, lit by `glow` (given the nearness of each point, -1 to 1).
    fn wall(
        &self,
        p: &egui::Painter,
        path: impl Iterator<Item = egui::Vec2>,
        (low, high): (f32, f32),
        glow: impl Fn(f32) -> (Color32, Color32),
    ) {
        let mut mesh = egui::Mesh::default();
        let (mut top, mut foot) = (Vec::new(), Vec::new());
        for at in path {
            let (upper, near) = self.camera.see([at.x, high, at.y]);
            let (lower, _) = self.camera.see([at.x, low, at.y]);
            let (body, rim) = glow((near / self.span).clamp(-1., 1.));
            mesh.colored_vertex(upper, body);
            mesh.colored_vertex(lower, fade(body, 0.35));
            top.push((upper, rim));
            foot.push(lower);
        }
        for i in 0..(top.len().saturating_sub(1)) as u32 {
            let q = i * 2;
            mesh.add_triangle(q, q + 1, q + 2);
            mesh.add_triangle(q + 1, q + 3, q + 2);
        }
        p.add(Shape::mesh(mesh));
        for pair in top.windows(2) {
            p.line_segment([pair[0].0, pair[1].0], Stroke::new(1.5_f32, pair[0].1));
        }
        p.add(Shape::line(
            foot,
            Stroke::new(1.0_f32, fade(accent_cyan(), 0.16)),
        ));
    }

    /// What the cards stand on: the ribbon, the rings, the tiers.
    fn paint(&self, p: &egui::Painter, layout: Layout, time: f32) {
        let glass = mix(accent_cyan(), Color32::WHITE, 0.35);
        const N: usize = 140;
        match layout {
            Layout::Infinity => {
                paint_ellipse_glow(
                    p,
                    self.camera.aim,
                    vec2(self.a * 1.1, self.b * 0.7),
                    fade(accent_blue(), 0.1),
                );
                let half = FILM_H * 0.5;
                let path = |i: usize| self.ribbon(lerp(-PI, PI, i as f32 / N as f32));
                // The film itself: dark stock with a sheen where it is near.
                self.wall(p, (0..=N).map(path), (-half, half), |near| {
                    let lit = (near + 1.) * 0.5;
                    (
                        mix(
                            Color32::from_rgba_unmultiplied(8, 12, 22, 215),
                            fade(accent_blue(), 0.5),
                            0.1 + 0.2 * lit,
                        ),
                        fade(glass, 0.3 + 0.6 * lit),
                    )
                });
                // Perforations run along both edges, and a rule frames the pictures.
                let total = *self.film.last().unwrap_or(&1.);
                let holes = (total / 17.) as usize;
                for side in [-1., 1.] {
                    for n in 0..holes {
                        let s0 = side * self.along_film((n as f32 + 0.25) * 17.);
                        let s1 = side * self.along_film((n as f32 + 0.75) * 17.);
                        let (a, b) = (self.ribbon(s0), self.ribbon(s1));
                        let near = (self.camera.see([a.x, 0., a.y]).1 / self.span).clamp(-1., 1.);
                        for edge in [-1., 1.] {
                            let (low, high) = (edge * (half - 4.), edge * (half - 10.));
                            let hole = [(a, high), (b, high), (b, low), (a, low)]
                                .map(|(at, y)| self.camera.see([at.x, y, at.y]).0);
                            p.add(Shape::convex_polygon(
                                hole.to_vec(),
                                fade(
                                    mix(accent_cyan(), Color32::WHITE, 0.3),
                                    0.16 + 0.2 * (near + 1.) * 0.5,
                                ),
                                Stroke::NONE,
                            ));
                        }
                    }
                }
                for edge in [-1., 1.] {
                    let rule: Vec<Pos2> = (0..=N)
                        .map(|i| {
                            let at = path(i);
                            self.camera.see([at.x, edge * (FRAME_H * 0.5 + 2.), at.y]).0
                        })
                        .collect();
                    p.add(Shape::line(rule, Stroke::new(1.0_f32, fade(glass, 0.25))));
                }
                // A glint of the projector's light runs the length of it.
                for i in 0..4 {
                    let s = ((time * 0.04 + i as f32 / 4.).fract() * 2. - 1.) * PI;
                    let at = self.ribbon(s);
                    let (spark, _) = self.camera.see([at.x, half, at.y]);
                    paint_radial_glow(p, spark, 18., fade(glass, 0.5));
                    p.circle_filled(spark, 1.6, Color32::WHITE);
                }
            }
            Layout::Orbit => {
                paint_ellipse_glow(
                    p,
                    self.camera.aim,
                    vec2(self.b, self.b * 0.5),
                    fade(accent_blue(), 0.12),
                );
                let circle = |r: f32, y: f32| -> Vec<Pos2> {
                    (0..=N)
                        .map(|i| {
                            let a = i as f32 * TAU / N as f32;
                            self.camera.see([r * a.cos(), y, r * a.sin()]).0
                        })
                        .collect()
                };
                for ring in (0..3).rev() {
                    let r = self.ring(ring);
                    // Each ring is a solid band of glass: a flat top that
                    // the tiles stand on, with a wall under its near edge
                    // and, round the back, under its inner one.
                    let (r0, r1, deep) = (r - 11., r + 11., 9.);
                    let round = |from: f32, radius: f32| {
                        (0..=N).map(move |i| {
                            let a = from + i as f32 * PI / N as f32;
                            vec2(radius * a.cos(), radius * a.sin())
                        })
                    };
                    let side = |near: f32| {
                        let lit = (near + 1.) * 0.5;
                        (
                            mix(rgb(8, 16, 32), fade(accent_blue(), 0.7), 0.15 + 0.3 * lit),
                            fade(glass, 0.25 + 0.55 * lit),
                        )
                    };
                    self.wall(p, round(PI, r0), (-deep, 0.), side);
                    let mut top = egui::Mesh::default();
                    for i in 0..=N {
                        let a = i as f32 * TAU / N as f32;
                        let lit = (a.sin() + 1.) * 0.5;
                        for (radius, shade) in [(r0, 0.), (r1, 0.12)] {
                            let (at, _) = self.camera.see([radius * a.cos(), 0., radius * a.sin()]);
                            top.colored_vertex(
                                at,
                                mix(
                                    Color32::from_rgba_unmultiplied(10, 20, 38, 235),
                                    fade(accent_cyan(), 0.55),
                                    shade + 0.1 + 0.16 * lit,
                                ),
                            );
                        }
                    }
                    for i in 0..N as u32 {
                        let q = i * 2;
                        top.add_triangle(q, q + 1, q + 2);
                        top.add_triangle(q + 1, q + 3, q + 2);
                    }
                    p.add(Shape::mesh(top));
                    self.wall(p, round(0., r1), (-deep, 0.), side);
                    for (radius, width, strength) in [(r0, 1.2_f32, 0.45), (r1, 1.6, 0.75)] {
                        p.add(Shape::line(
                            circle(radius, 0.),
                            Stroke::new(width, fade(glass, strength)),
                        ));
                    }
                    p.add(Shape::line(
                        circle(r1 + 3., 0.),
                        Stroke::new(5.0_f32, fade(glass, 0.07)),
                    ));
                    // Its reticle: fine graduations on the top face, longer
                    // every fifth, turning slowly, each ring its own way.
                    let marks = (r * 0.42) as usize / 5 * 5;
                    let drift = time * 0.03 * if ring % 2 == 0 { 1. } else { -1. };
                    for i in 0..marks {
                        let a = i as f32 * TAU / marks as f32 + drift;
                        let long = i % 5 == 0;
                        let at = |radius: f32| {
                            self.camera.see([radius * a.cos(), 0., radius * a.sin()]).0
                        };
                        p.line_segment(
                            [at(r1 - 1.5), at(r1 - if long { 9. } else { 4.5 })],
                            Stroke::new(1.0_f32, fade(glass, if long { 0.6 } else { 0.32 })),
                        );
                    }
                    // Pointers mark its four quarters.
                    for quarter in 0..4 {
                        let a = quarter as f32 * FRAC_PI_2 + FRAC_PI_2;
                        let at = |radius: f32, turn: f32| {
                            let a = a + turn;
                            self.camera.see([radius * a.cos(), 0., radius * a.sin()]).0
                        };
                        let spread = 5. / r;
                        p.add(Shape::convex_polygon(
                            vec![at(r1 + 3., 0.), at(r1 + 10., spread), at(r1 + 10., -spread)],
                            fade(glass, 0.7),
                            Stroke::NONE,
                        ));
                    }
                    // A bead of light circles each one.
                    let a = time * (0.22 - 0.05 * ring as f32) + ring as f32 * 2.;
                    let (bead, _) = self.camera.see([r1 * a.cos(), 0., r1 * a.sin()]);
                    paint_radial_glow(p, bead, 14., fade(glass, 0.6));
                    p.circle_filled(bead, 1.8, Color32::WHITE);
                }
                // Graduations round the rim turn slowly.
                for i in 0..96 {
                    let a = i as f32 * TAU / 96. + time * 0.02;
                    let long = if i % 8 == 0 { 0.06 } else { 0.03 };
                    let at = |r: f32| self.camera.see([r * a.cos(), 0., r * a.sin()]).0;
                    p.line_segment(
                        [at(self.b * 1.1), at(self.b * (1.1 + long))],
                        Stroke::new(1.0_f32, fade(glass, 0.22)),
                    );
                }
                // The plinth under the card in focus.
                for (r, strength) in [(self.a * 0.5, 0.5), (self.a * 0.56, 0.18)] {
                    p.add(Shape::line(
                        circle(r, 0.),
                        Stroke::new(1.3_f32, fade(glass, strength)),
                    ));
                }
            }
            _ => {
                // The stands are built solid, far tiers first: each tier is a
                // terrace, the stairways that climb from it to the next, and
                // the wall it stands on, which parts to let the stairs through.
                const RISE: f32 = 80.;
                const STAIRS: [f32; 3] = [-SIDE_STAIRS, 0., SIDE_STAIRS];
                let concrete = rgb(13, 20, 36);
                let see = |turn: f32, across: f32, y: f32, r: f32| {
                    let (sin, cos) = turn.sin_cos();
                    self.camera
                        .see([r * sin + across * cos, y, across * sin - r * cos])
                        .0
                };
                let end = STANDS_END + 0.06;
                // A band of the stands between two turns: `at` gives the two
                // edges of the band for each turn along it.
                let band = |from: f32,
                            to: f32,
                            at: &dyn Fn(f32) -> (Pos2, Pos2),
                            a: Color32,
                            b: Color32| {
                    let steps = (((to - from) * 40.) as usize).max(2);
                    let mut mesh = egui::Mesh::default();
                    for i in 0..=steps {
                        let (upper, lower) = at(lerp(from, to, i as f32 / steps as f32));
                        mesh.colored_vertex(upper, a);
                        mesh.colored_vertex(lower, b);
                    }
                    for i in 0..steps as u32 {
                        let q = i * 2;
                        mesh.add_triangle(q, q + 1, q + 2);
                        mesh.add_triangle(q + 1, q + 3, q + 2);
                    }
                    p.add(Shape::mesh(mesh));
                };
                // Half a flight from (`r0`, `y0`) up to (`r1`, `y1`) at `turn`.
                // The stairs run half sunk: the lower half of each flight
                // stands on a terrace, the upper half is cut into the next,
                // so every flight meets a terrace level with its floor.
                let half_flight = |turn: f32,
                                   (r0, y0): (f32, f32),
                                   (r1, y1): (f32, f32),
                                   sunk: bool,
                                   dim: f32| {
                    const STEPS: usize = 5;
                    for side in [-1., 1.] {
                        let x = side * (AISLE + if sunk { 0. } else { 3. });
                        // Standing: a cheek wall under the slope. Sunk: the
                        // cut face of the terrace above it.
                        let corner = if sunk {
                            see(turn, x, y1, r0)
                        } else {
                            see(turn, x, y0, r1)
                        };
                        // Seen edge on this is a sliver: it is filled without
                        // an outline, which would throw a long spike, and
                        // only its slope is drawn.
                        p.add(Shape::convex_polygon(
                            vec![see(turn, x, y0, r0), see(turn, x, y1, r1), corner],
                            fade(
                                mix(concrete, accent_blue(), if sunk { 0.06 } else { 0.2 }),
                                0.96 * dim,
                            ),
                            Stroke::NONE,
                        ));
                        p.line_segment(
                            [see(turn, x, y0, r0), see(turn, x, y1, r1)],
                            Stroke::new(1.0_f32, fade(glass, 0.35 * dim)),
                        );
                    }
                    for n in (0..STEPS).rev() {
                        let ra = lerp(r0, r1, n as f32 / STEPS as f32);
                        let rb = lerp(r0, r1, (n + 1) as f32 / STEPS as f32);
                        let y = lerp(y0, y1, (n + 1) as f32 / STEPS as f32);
                        let below = y - (y1 - y0) / STEPS as f32;
                        let tread = [
                            see(turn, -AISLE, y, rb),
                            see(turn, AISLE, y, rb),
                            see(turn, AISLE, y, ra),
                            see(turn, -AISLE, y, ra),
                        ];
                        let riser = [
                            tread[3],
                            tread[2],
                            see(turn, AISLE, below, ra),
                            see(turn, -AISLE, below, ra),
                        ];
                        p.add(Shape::convex_polygon(
                            riser.to_vec(),
                            fade(concrete, dim),
                            Stroke::NONE,
                        ));
                        p.add(Shape::convex_polygon(
                            tread.to_vec(),
                            fade(mix(concrete, accent_cyan(), 0.3), dim),
                            Stroke::NONE,
                        ));
                        p.line_segment(
                            [tread[3], tread[2]],
                            Stroke::new(1.2_f32, fade(glass, 0.75 * dim)),
                        );
                    }
                };
                // The crown: a high back wall behind the top tier, with a lit
                // cornice and lamp standards along it.
                {
                    // It stands on the top terrace, at its back edge.
                    let (radius, _) = self.tier(TIERS_DRAWN);
                    let (_, floor) = self.tier(TIERS_DRAWN - 1);
                    let top = floor + 118.;
                    band(
                        -end,
                        end,
                        &|turn| (see(turn, 0., top, radius), see(turn, 0., floor, radius)),
                        fade(mix(concrete, accent_cyan(), 0.3), 0.9),
                        fade(mix(concrete, accent_blue(), 0.08), 0.95),
                    );
                    // The cornice overhangs the wall a little.
                    band(
                        -end,
                        end,
                        &|turn| {
                            (
                                see(turn, 0., top + 9., radius - 14.),
                                see(turn, 0., top, radius),
                            )
                        },
                        fade(mix(concrete, glass, 0.5), 0.95),
                        fade(mix(concrete, accent_cyan(), 0.25), 0.95),
                    );
                    for (lift, pull, width, strength) in [
                        (9., 14., 5.0_f32, 0.1),
                        (9., 14., 1.8, 0.85),
                        (0., 0., 1.0, 0.35),
                    ] {
                        let line: Vec<Pos2> = (0..=80)
                            .map(|i| {
                                see(
                                    lerp(-end, end, i as f32 / 80.),
                                    0.,
                                    top + lift,
                                    radius - pull,
                                )
                            })
                            .collect();
                        p.add(Shape::line(line, Stroke::new(width, fade(glass, strength))));
                    }
                    let lamps = 12;
                    for i in 0..=lamps {
                        let turn = lerp(-end, end, i as f32 / lamps as f32);
                        let (foot, head) = (
                            see(turn, 0., floor, radius - 1.),
                            see(turn, 0., top + 30., radius - 14.),
                        );
                        p.line_segment([foot, head], Stroke::new(1.4_f32, fade(glass, 0.4)));
                        paint_radial_glow(p, head, 20., fade(glass, 0.5));
                        p.circle_filled(head, 2.2, Color32::WHITE);
                    }
                }
                for row in (0..TIERS_DRAWN).rev() {
                    let (radius, floor) = self.tier(row);
                    let (above_r, _) = self.tier(row + 1);
                    // Tiers fade a little as they climb away.
                    let dim = 1. - 0.07 * row as f32;
                    // The terrace the seats stand on.
                    band(
                        -end,
                        end,
                        &|turn| (see(turn, 0., floor, above_r), see(turn, 0., floor, radius)),
                        fade(mix(concrete, accent_blue(), 0.1), 0.9 * dim),
                        fade(mix(concrete, accent_blue(), 0.28), 0.9 * dim),
                    );
                    // A walkway is scored along the front of it.
                    let walk = lerp(radius, above_r, STAIR_FOOT);
                    let line: Vec<Pos2> = (0..=60)
                        .map(|i| see(lerp(-end, end, i as f32 / 60.), 0., floor, walk))
                        .collect();
                    p.add(Shape::line(
                        line,
                        Stroke::new(1.0_f32, fade(glass, 0.1 * dim)),
                    ));
                    // A flight sets off from the back of the walkway and
                    // climbs to the top edge of the wall behind, where the
                    // next terrace begins: between flights is a landing.
                    if row + 1 < TIERS_DRAWN {
                        for turn in STAIRS {
                            half_flight(turn, (walk, floor), (above_r, floor + RISE), false, dim);
                        }
                    }
                    // The wall under it.
                    band(
                        -end,
                        end,
                        &|turn| {
                            (
                                see(turn, 0., floor, radius),
                                see(turn, 0., floor - RISE, radius),
                            )
                        },
                        fade(mix(concrete, accent_cyan(), 0.22), 0.96 * dim),
                        fade(concrete, 0.96 * dim),
                    );
                    // Glass rails: along the front, open where the stairs
                    // arrive, and across each end of the terrace.
                    const RAIL: f32 = 17.;
                    let pane = fade(glass, 0.1 * dim);
                    let gap = (AISLE + 3.) / radius;
                    let edges = [
                        -end,
                        -SIDE_STAIRS - gap,
                        -SIDE_STAIRS + gap,
                        -gap,
                        gap,
                        SIDE_STAIRS - gap,
                        SIDE_STAIRS + gap,
                        end,
                    ];
                    for part in edges.chunks(2) {
                        band(
                            part[0],
                            part[1],
                            &|turn| {
                                (
                                    see(turn, 0., floor + RAIL, radius),
                                    see(turn, 0., floor, radius),
                                )
                            },
                            fade(glass, 0.2 * dim),
                            pane,
                        );
                        for (lift, width, strength) in [(RAIL, 1.5_f32, 0.85), (0., 1.0, 0.3)] {
                            let line: Vec<Pos2> = (0..=24)
                                .map(|i| {
                                    see(
                                        lerp(part[0], part[1], i as f32 / 24.),
                                        0.,
                                        floor + lift,
                                        radius,
                                    )
                                })
                                .collect();
                            p.add(Shape::line(
                                line,
                                Stroke::new(width, fade(glass, strength * dim)),
                            ));
                        }
                        for turn in part {
                            p.line_segment(
                                [
                                    see(*turn, 0., floor + RAIL, radius),
                                    see(*turn, 0., floor, radius),
                                ],
                                Stroke::new(1.3_f32, fade(glass, 0.7 * dim)),
                            );
                        }
                    }
                    for turn in [-end, end] {
                        let corner = |r: f32, y: f32| see(turn, 0., floor + y, r);
                        p.add(Shape::convex_polygon(
                            vec![
                                corner(radius, RAIL),
                                corner(above_r, RAIL),
                                corner(above_r, 0.),
                                corner(radius, 0.),
                            ],
                            fade(glass, 0.14 * dim),
                            Stroke::new(1.2_f32, fade(glass, 0.6 * dim)),
                        ));
                    }
                }
                // The last flights come down to the floor of the stage.
                let (radius, floor) = self.tier(0);
                for turn in STAIRS {
                    half_flight(
                        turn,
                        (radius - self.b * (1. - STAIR_FOOT), floor - RISE),
                        (radius, floor),
                        false,
                        1.,
                    );
                }
                // The stage: a lit dais under the card in focus.
                let dais = self.hero.center_bottom() + vec2(0., 8.);
                let size = vec2(self.hero.width() * 0.58, 15.);
                paint_ellipse_glow(
                    p,
                    dais - vec2(0., 14.),
                    size * vec2(1.5, 4.),
                    fade(accent_cyan(), 0.2),
                );
                p.add(egui::epaint::EllipseShape::filled(
                    dais,
                    size,
                    fade(accent_cyan(), 0.1),
                ));
                for (grow, strength) in [(1., 0.75), (0.84, 0.3), (1.14, 0.2)] {
                    p.add(egui::epaint::EllipseShape::stroke(
                        dais,
                        size * grow,
                        Stroke::new(1.4_f32, fade(glass, strength)),
                    ));
                }
            }
        }
    }
}

/// Empty bubbles rising behind the ones that carry something.
fn paint_bubble_set(p: &egui::Painter, view: Rect, time: f32) {
    for j in 0..16u32 {
        let (hx, hy, hr) = (hash01(j * 7 + 1), hash01(j * 7 + 2), hash01(j * 7 + 3));
        let r = 4. + 16. * hr * hr;
        let travel = view.height() + 2. * r;
        let at = pos2(
            view.left() + hx * view.width() + (time * 0.3 + j as f32).sin() * 9.,
            view.bottom() + r - (hy * travel + time * (5. + 9. * hr)).rem_euclid(travel),
        );
        p.circle_filled(at, r, Color32::from_white_alpha(5));
        p.circle_stroke(at, r, Stroke::new(1.0_f32, Color32::from_white_alpha(26)));
        p.circle_filled(
            at - vec2(r * 0.35, r * 0.4),
            r * 0.16,
            Color32::from_white_alpha(50),
        );
    }
}

impl FocusList {
    /// The streaming layouts: the focus holds its place and the list flows
    /// through it, earlier items to the left, later ones to the right.
    #[allow(clippy::too_many_arguments)]
    fn show_stream(
        &mut self,
        ui: &mut Ui,
        view: Rect,
        layout: Layout,
        total: usize,
        selected: usize,
        reveal: bool,
        snap: bool,
        mut add_row: impl FnMut(&mut Ui, &Slot),
    ) {
        self.cols = 1;
        self.page = 5;
        let dt = ui.input(|i| i.stable_dt).min(0.05);
        let now = ui.input(|i| i.time);
        let time = now as f32;
        let goal = selected as f32;
        // The wheel looks along the stream without changing the selection.
        if reveal {
            self.target = 0.;
        }
        if ui.rect_contains_pointer(view) {
            self.target -= ui.input(|i| i.smooth_scroll_delta.y) / 50.;
        }
        self.target = self
            .target
            .clamp(-goal, (total.saturating_sub(1)) as f32 - goal);
        let aim = goal + self.target;
        // The film is a loop with no end: the last frame runs on into the
        // first, and the focus takes the short way round.
        let lap = total.max(1) as f32;
        // The set is built once a frame and serves all that follows.
        let bubbles = layout == Layout::Bubbles;
        let scene = (!bubbles).then(|| Scene::new(layout, view));
        let around = match (&scene, layout) {
            (Some(scene), Layout::Infinity | Layout::Orbit | Layout::Arena) => {
                Some(scene.reach(layout))
            }
            // Bubbles drift round in a ring of their own.
            (None, _) => Some(stream_reach(layout) as i64),
            _ => None,
        };
        let endless = around.is_some_and(|reach| total as i64 > 2 * reach + 1);
        if endless {
            self.focus += lap * ((aim - self.focus) / lap).round();
        }
        if (self.focus - aim).abs() > 4. {
            self.focus = aim + 4. * (self.focus - aim).signum();
        }
        self.focus += (aim - self.focus) * (1. - (-dt * 12.).exp());
        if snap || (self.focus - aim).abs() < 0.002 {
            self.focus = aim;
        }
        // The set is alive: bubbles bob, light runs along the ribbon. It
        // rests while the window is not the one in use.
        if ui.input(|i| i.focused) {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(33));
        }
        if self.focus != aim {
            ui.ctx().request_repaint();
        }

        let c = view.center();
        let set = ui.painter().with_clip_rect(view);
        match &scene {
            Some(scene) => scene.paint(&set, layout, time),
            None => paint_bubble_set(&set, view, time),
        }

        let reach = scene
            .as_ref()
            .map_or(stream_reach(layout) as i64, |scene| scene.reach(layout));
        let since = now - *self.dealt_at.get_or_insert(now);
        let near = self.focus.round() as i64;
        let mut tiles = Vec::new();
        for place in near - reach..=near + reach {
            let i = if endless {
                place.rem_euclid(total as i64)
            } else {
                place
            };
            if !(0..total as i64).contains(&i) {
                continue;
            }
            let i = i as usize;
            let u = place as f32 - self.focus;
            let lo = u.floor();
            let part = smoothstep(u - lo);
            let t = smoothstep(1. - u.abs());
            let arrive = (((since - u.abs() as f64 * STAGGER * 1.5) / 0.3).clamp(0., 1.)) as f32;
            let arrive = 1. - (1. - arrive).powi(3);
            if arrive < 1. {
                ui.ctx().request_repaint();
            }
            let tile = if let Some(scene) = &scene {
                // Glide between the seats either side of where it is.
                let (from, near_a) = scene.stand(layout, lo as i32);
                let (to, near_b) = scene.stand(layout, lo as i32 + 1);
                // In the stands a tile walks to its next seat: along the
                // terrace, and by the stairs when the seat is on another.
                let walking = layout == Layout::Arena && lo != 0. && lo != -1.;
                let (from, to, part, near_a, near_b) = if walking {
                    let (stand, near) = scene.walk(lo as i32, part);
                    (stand, stand, 0., near, near)
                } else {
                    (from, to, part, near_a, near_b)
                };
                let lift = vec2(0., 18. * (1. - arrive));
                let hit = Rect::from_points(
                    &[
                        (0., 0.),
                        (0.25, 0.),
                        (0.5, 0.),
                        (0.75, 0.),
                        (1., 0.),
                        (0., 1.),
                        (0.25, 1.),
                        (0.5, 1.),
                        (0.75, 1.),
                        (1., 1.),
                    ]
                    .map(|(u, v)| {
                        let (a, b) = (from.at(u, v), to.at(u, v));
                        a + (b - a) * part + lift
                    }),
                );
                let natural = vec2(lerp(SEAT_W, scene.hero.width(), t), CARD_H + HERO_EXTRA * t);
                let far = 1. - (lerp(near_a, near_b, part) / scene.span).clamp(-1., 1.);
                Tile {
                    slot: Slot {
                        row: i,
                        rect: Rect::from_min_size(hit.min, natural),
                        hit,
                        hero: t,
                        selected: i == selected,
                        warp: Warp::NONE,
                        depth: 0.3 * far,
                        // Frames of film are square and cast no shadow.
                        shape: if layout == Layout::Infinity && t < 0.5 {
                            TileShape::Patch
                        } else {
                            TileShape::Bar
                        },
                    },
                    scale: 1.,
                    opacity: arrive,
                    // At rest the card in focus is drawn directly, crisp.
                    bend: (u != 0.).then_some(Bend::Blend(from, to, part, lift)),
                }
            } else {
                let (a, b) = (
                    bubble_spot(lo as i32, i, view),
                    bubble_spot(lo as i32 + 1, i, view),
                );
                let drift = vec2(
                    (time * 0.6 + i as f32 * 1.7).sin() * 3.,
                    (time * 0.5 + i as f32 * 2.3).cos() * 4.,
                ) * (1. - t);
                let width = lerp(a.width, b.width, part) * (0.6 + 0.4 * arrive);
                let mut scale = lerp(a.k, b.k, part);
                if scale > 0.97 {
                    scale = 1.;
                }
                // The cloud hangs in depth and turns slowly, so bubbles pass
                // in front of and behind one another around the one in focus.
                let flat = (a.at + (b.at - a.at) * part) * (0.8 + 0.2 * arrive) + drift;
                let deep = (hash01(i as u32 * 5 + 3) * 2. - 1.) * 300. * (1. - t)
                    + (time * 0.21 + i as f32 * 1.3).sin() * 40. * (1. - t);
                let (sin, cos) =
                    (0.45 * (time * 0.11).sin() + 0.2 * (time * 0.047).cos()).sin_cos();
                let nearness = flat.x * sin + deep * cos;
                let grow = 1000. / (1000. - nearness).max(400.);
                let at = c + vec2(flat.x * cos - deep * sin, flat.y) * grow;
                let width = width * grow;
                let scale = (scale * grow).min(1.);
                let far = (0.5 - nearness / 700.).clamp(0., 1.);
                let hit = Rect::from_center_size(at, egui::Vec2::splat(width));
                Tile {
                    slot: Slot {
                        row: i,
                        rect: Rect::from_min_size(hit.min, hit.size() / scale),
                        hit,
                        hero: t,
                        selected: i == selected,
                        warp: Warp::NONE,
                        depth: lerp(a.depth, b.depth, part) * 0.4 + 0.75 * far * (1. - t),
                        shape: TileShape::Bubble,
                    },
                    scale,
                    opacity: arrive,
                    bend: None,
                }
            };
            if !tile.slot.hit.intersects(view) {
                continue;
            }
            if i == selected {
                self.selected_rect = Some(tile.slot.hit);
            }
            tiles.push(tile);
        }
        paint_tiles(ui, view, tiles, &mut add_row);
    }
}

/// Hand each tile to the caller to paint, far ones first so that whatever is
/// in focus lies over its neighbours, then shrink it into place.
fn paint_tiles(
    ui: &mut Ui,
    view: Rect,
    mut tiles: Vec<Tile>,
    add_row: &mut impl FnMut(&mut Ui, &Slot),
) {
    tiles.sort_by(|a, b| {
        let key = |t: &Tile| t.slot.hero * 10. - t.slot.depth;
        key(a).total_cmp(&key(b))
    });
    let clip = view.intersect(ui.clip_rect());
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(view));
    child.style_mut().interaction.selectable_labels = false;
    for tile in &tiles {
        // What cannot be seen is not painted, shaped or bent.
        if tile.opacity <= 0.004 {
            continue;
        }
        let min = tile.slot.rect.min.to_vec2();
        let transform = TSTransform::new(min * (1. - tile.scale), tile.scale);
        child.set_opacity(tile.opacity);
        if let Some(bend) = tile.bend {
            // The card paints flat; its triangles are then stood in place.
            child.set_clip_rect(Rect::EVERYTHING);
            let start = child.painter().add(Shape::Noop);
            add_row(&mut child, &tile.slot);
            let from = tile.slot.rect;
            let slot = Some(tile.slot.row as u64);
            match bend {
                // Flat panels seen in perspective keep their straight
                // edges; only curved stands need corners added to bend.
                Bend::Blend(a, b, part, lift) => {
                    warp_since(&child, start, clip, a.curved() || b.curved(), slot, |at| {
                        let at = (at - from.min) / from.size();
                        let (a, b) = (a.at(at.x, at.y), b.at(at.x, at.y));
                        a + (b - a) * part + lift
                    })
                }
                Bend::Globe {
                    centre,
                    radius,
                    flat,
                } => warp_since(&child, start, clip, true, slot, |at| {
                    let part = (at - from.min) / from.size();
                    on_globe(centre, radius, flat.min + part * flat.size())
                }),
                Bend::Drum {
                    centre,
                    radius,
                    squeeze,
                    flat,
                } => warp_since(&child, start, clip, true, slot, |at| {
                    let part = (at - from.min) / from.size();
                    on_drum(centre, radius, squeeze, flat.min + part * flat.size())
                }),
            }
        } else if tile.scale == 1. {
            child.set_clip_rect(clip);
            add_row(&mut child, &tile.slot);
        } else {
            // The card paints at its natural size; shrink it onto the stage.
            child.set_clip_rect(transform.inverse().mul_rect(clip));
            let start = child.painter().add(Shape::Noop);
            add_row(&mut child, &tile.slot);
            transform_since(&child, start, transform);
        }
    }
}

/// A whole drum lying across the stage: its dark body, lit along the line
/// facing the viewer, and a polished cap bowing out at each end.
fn paint_barrel(p: &egui::Painter, centre: Pos2, radius: f32, half: f32, squeeze: f32) {
    const N: usize = 36;
    let turn = |i: usize| lerp(-FRAC_PI_2, FRAC_PI_2, i as f32 / N as f32);
    let edge = |turn: f32| half * (1. - squeeze * (1. - turn.cos()));
    let strip = |columns: &dyn Fn(f32) -> Vec<(f32, Color32)>| {
        let mut mesh = egui::Mesh::default();
        let mut across = 0;
        for i in 0..=N {
            let theta = turn(i);
            let row = columns(theta);
            across = row.len() as u32;
            for (x, color) in row {
                mesh.colored_vertex(centre + vec2(x, radius * theta.sin()), color);
            }
        }
        for i in 0..N as u32 {
            for c in 0..across - 1 {
                let q = i * across + c;
                mesh.add_triangle(q, q + 1, q + across);
                mesh.add_triangle(q + 1, q + across + 1, q + across);
            }
        }
        p.add(Shape::mesh(mesh));
    };
    // The body: darkest where it turns away.
    strip(&|theta| {
        let lit = theta.cos().max(0.);
        let body = mix(rgb(3, 6, 13), rgb(15, 23, 42), lit);
        let body = fade(body, 0.9 * smoothstep(lit * 3.));
        vec![(-edge(theta), body), (edge(theta), body)]
    });
    // The caps: polished metal hoops seen almost edge on, so each shows as
    // a crescent, widest at the row facing the viewer. Across the hoop run
    // a bright lip next to the tiles, a dark groove, the rounded band with
    // its highlight, and a thin light along the outer edge.
    let glass = mix(accent_cyan(), Color32::WHITE, 0.5);
    let steel = rgb(34, 66, 104);
    let dark = rgb(5, 10, 20);
    let thick = |theta: f32| 9. + 31. * theta.cos().max(0.);
    for side in [-1., 1.] {
        // A faint light spills from the hoop onto the stage.
        strip(&|theta| {
            let lit = theta.cos().max(0.);
            let outer = side * (edge(theta) - 4. + thick(theta));
            vec![
                (outer - side * 2., fade(accent_cyan(), 0.16 * lit)),
                (outer + side * 16., Color32::TRANSPARENT),
            ]
        });
        strip(&|theta| {
            let lit = theta.cos().max(0.);
            let shown = smoothstep(lit * 5.);
            // Light from above: a hot spot on the upper curve and a softer
            // answer from below.
            let shine = (-((theta + 0.42) / 0.3).powi(2)).exp()
                + 0.4 * (-((theta - 0.75) / 0.22).powi(2)).exp();
            let wide = thick(theta);
            let inner = side * (edge(theta) - 4.);
            let at = |part: f32| inner + side * wide * part;
            let tone = |base: Color32, gloss: f32| {
                fade(
                    mix(
                        mix(dark, base, 0.35 + 0.65 * lit),
                        Color32::WHITE,
                        gloss * shine,
                    ),
                    shown,
                )
            };
            vec![
                (at(0.), tone(dark, 0.)),
                (at(0.05), tone(glass, 0.5)),
                (at(0.11), tone(glass, 0.3)),
                (at(0.17), tone(dark, 0.05)),
                (at(0.27), tone(rgb(16, 34, 60), 0.1)),
                (at(0.42), tone(steel, 0.45)),
                (at(0.54), tone(mix(steel, glass, 0.55), 0.85)),
                (at(0.64), tone(steel, 0.4)),
                (at(0.82), tone(rgb(12, 24, 44), 0.08)),
                (at(0.92), tone(mix(steel, glass, 0.4), 0.3)),
                (at(1.), tone(dark, 0.)),
            ]
        });
        for (part, width, strength) in [(0.08, 1.4_f32, 0.6), (0.54, 1.0, 0.22), (0.95, 1.0, 0.4)] {
            let line: Vec<Pos2> = (0..=N)
                .map(|i| {
                    let theta = turn(i);
                    centre
                        + vec2(
                            side * (edge(theta) - 4. + thick(theta) * part),
                            radius * theta.sin(),
                        )
                })
                .filter(|at| (at.y - centre.y).abs() < radius * 0.985)
                .collect();
            p.add(Shape::line(line, Stroke::new(width, fade(glass, strength))));
        }
    }
}

/// A slim scroll thumb down the right edge. `shown` is the visible share of
/// the content, `at` the position from 0 to 1. Returns where it was dragged to.
fn scrollbar(ui: &mut Ui, view: Rect, shown: f32, at: f32) -> Option<f32> {
    let track = Rect::from_min_max(
        pos2(view.right() - 5., view.top() + 6.),
        pos2(view.right() - 1., view.bottom() - 6.),
    );
    let len = (track.height() * shown).clamp(28., track.height());
    let top = track.top() + (track.height() - len) * at.clamp(0., 1.);
    let grab = ui.interact(
        track.expand2(vec2(5., 0.)),
        ui.id().with("deck_scroll"),
        Sense::click_and_drag(),
    );
    let strength = if grab.hovered() || grab.dragged() {
        0.75
    } else {
        0.3
    };
    ui.painter().with_clip_rect(view).rect_filled(
        Rect::from_min_size(pos2(track.left(), top), vec2(track.width(), len)),
        2.,
        fade(INK_DIM, strength),
    );
    grab.interact_pointer_pos()
        .filter(|_| grab.is_pointer_button_down_on())
        .map(|pos| {
            ((pos.y - track.top() - len * 0.5) / (track.height() - len).max(1.)).clamp(0., 1.)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(
        list: &mut FocusList,
        layout: Layout,
        total: usize,
        selected: usize,
    ) -> Vec<(usize, Rect, Rect)> {
        let ctx = egui::Context::default();
        let mut seen = Vec::new();
        for frame in 0..40 {
            seen.clear();
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(600., 500.))),
                time: Some(frame as f64 / 60.),
                predicted_dt: 1. / 60.,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    list.show(
                        ui,
                        Stage::new(layout, 0.75),
                        total,
                        selected,
                        true,
                        |_, slot| {
                            seen.push((slot.row, slot.rect, slot.hit));
                        },
                    );
                });
            });
        }
        seen
    }

    #[test]
    fn only_visible_rows_are_laid_out() {
        let mut list = FocusList::default();
        let rows = run(&mut list, Layout::Deck, 5000, 0);
        assert!(rows.len() < 12, "{}", rows.len());
        assert!(rows.iter().any(|(row, ..)| *row == 0));
    }

    #[test]
    fn selection_is_revealed_and_grows() {
        let mut list = FocusList::default();
        let rows = run(&mut list, Layout::Deck, 5000, 3200);
        let (_, hero, _) = rows
            .iter()
            .find(|(row, ..)| *row == 3200)
            .expect("selected row shown");
        assert!((hero.height() - (CARD_H + HERO_EXTRA)).abs() < 0.5);
        assert!(hero.top() >= 0. && hero.bottom() <= 500.);
        let (_, other, _) = rows.iter().find(|(row, ..)| *row == 3198).unwrap();
        assert!((other.height() - CARD_H).abs() < 0.5);
        // Rows never overlap, whatever the hero is doing.
        let mut sorted = rows.clone();
        sorted.sort_by_key(|(row, ..)| *row);
        for pair in sorted.windows(2) {
            assert!(pair[0].1.bottom() <= pair[1].1.top() + 0.01);
        }
    }

    /// Every wrapped layout stays virtualized, faces the selection to the
    /// front at full size, and shrinks what is further round the drum.
    #[test]
    fn drum_layouts_centre_the_selection() {
        for layout in [
            Layout::Cylinder,
            Layout::Lattice,
            Layout::Honeycomb,
            Layout::Sphere,
        ] {
            let mut list = FocusList::default();
            let tiles = run(&mut list, layout, 5000, 3200);
            assert!(tiles.len() < 120, "{layout:?}: {}", tiles.len());
            let (_, natural, hit) = tiles
                .iter()
                .find(|(row, ..)| *row == 3200)
                .expect("selected tile shown");
            assert!((hit.center().y - 250.).abs() < 30., "{layout:?}: {hit:?}");
            // The globe wraps even the tile at the front, a little.
            let slack = if layout == Layout::Sphere {
                natural.width() * 0.12
            } else {
                0.5
            };
            assert!((natural.width() - hit.width()).abs() < slack, "{layout:?}");
            assert!(
                (hit.center().x - 300.).abs() < 40. || layout != Layout::Sphere,
                "{layout:?}: {hit:?}"
            );
            assert!(tiles
                .iter()
                .all(|(_, _, hit)| hit.height() >= 1.5 && hit.width() > 1.));
            assert!(
                tiles
                    .iter()
                    .any(|(_, natural, hit)| hit.height() < natural.height() * 0.9),
                "{layout:?}: nothing recedes"
            );
            assert_eq!(list.cols() > 1, layout == Layout::Sphere);
        }
    }

    /// The streaming layouts hold the selection at their focus, show only
    /// its neighbours, and nothing else comes close to it in size.
    #[test]
    fn streams_hold_the_selection_at_the_focus() {
        for layout in Layout::ALL.into_iter().filter(|l| l.streams()) {
            let mut list = FocusList::default();
            let tiles = run(&mut list, layout, 5000, 3200);
            assert!(
                tiles.len() <= 2 * stream_reach(layout) as usize + 1,
                "{layout:?}"
            );
            assert!(tiles.len() > 6, "{layout:?}: {}", tiles.len());
            let (_, natural, hit) = tiles
                .iter()
                .find(|(row, ..)| *row == 3200)
                .expect("selected shown");
            assert!((hit.center().x - 300.).abs() < 2., "{layout:?}: {hit:?}");
            assert!((natural.width() - hit.width()).abs() < 0.5, "{layout:?}");
            for (row, _, other) in &tiles {
                assert!(
                    *row == 3200 || other.width() < hit.width() * 0.85,
                    "{layout:?} {row}"
                );
            }
        }
    }
}
