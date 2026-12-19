//! The focus deck: a virtualized list on a curved stage. The selected card
//! swells into a hero while its neighbours fall away into the distance.
use super::theme::{fade, lerp, paint_vertical_gradient, Warp, BG_DEEP, INK_DIM};
use egui::{pos2, vec2, Rect, Sense, Ui};

pub const CARD_H: f32 = 54.0;
pub const HERO_EXTRA: f32 = 42.0;
pub const GAP: f32 = 7.0;
const PITCH: f32 = CARD_H + GAP;
const PAD_TOP: f32 = 10.0;
const PAD_BOTTOM: f32 = 14.0;
const SIDE: f32 = 12.0;

/// Where one row sits this frame.
pub struct Slot {
    pub row: usize,
    pub rect: Rect,
    /// 0 for a resting card, 1 for the fully focused hero.
    pub hero: f32,
    pub selected: bool,
    pub warp: Warp,
}

/// Seconds each card trails the one above it when the deck is dealt.
const STAGGER: f64 = 0.024;

#[derive(Default)]
pub struct FocusList {
    focus: f32,
    scroll: f32,
    target: f32,
    dealt_at: Option<f64>,
}

fn smoothstep(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

impl FocusList {
    fn hero(&self, row: usize) -> f32 {
        smoothstep(1. - (row as f32 - self.focus).abs())
    }

    /// Top of a row in content space. Rows before the focus are unaffected;
    /// the swelling hero pushes everything after it down.
    fn top(&self, row: usize) -> f32 {
        let first = self.focus.floor().max(0.) as usize;
        let pushed: f32 = (first..first + 2)
            .filter(|&r| r < row)
            .map(|r| self.hero(r))
            .sum();
        PAD_TOP + row as f32 * PITCH + HERO_EXTRA * pushed
    }

    /// Deal the cards in afresh: they rise into place one after another.
    pub fn deal(&mut self) {
        self.dealt_at = None;
    }

    /// Rows that fit in a page, for PageUp/PageDown.
    pub fn page(height: f32) -> usize {
        (((height - HERO_EXTRA) / PITCH) as usize).max(2) - 1
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        total: usize,
        selected: usize,
        reveal: bool,
        mut add_row: impl FnMut(&mut Ui, &Slot),
    ) {
        let (view, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        let dt = ui.input(|i| i.stable_dt).min(0.05);
        let goal = selected as f32;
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
            self.target = self.target.clamp(lowest.min(top - peek), (top - peek).max(lowest));
            if selected == 0 {
                self.target = 0.;
            }
        }
        let hovered = ui.rect_contains_pointer(view);
        if hovered {
            let wheel = ui.input(|i| i.smooth_scroll_delta.y);
            if wheel != 0. {
                self.target -= wheel;
                self.scroll = self.target.clamp(0., max_scroll);
            }
        }
        self.target = self.target.clamp(0., max_scroll);
        self.scroll += (self.target - self.scroll) * (1. - (-dt * 22.).exp());
        if (self.scroll - self.target).abs() < 0.3 {
            self.scroll = self.target;
        }
        if self.focus != goal || self.scroll != self.target {
            ui.ctx().request_repaint();
        }

        let origin = view.top() - self.scroll;
        let lo = self.focus.floor().max(0.) as usize;
        let hi = (lo + 1).min(total.saturating_sub(1));
        let center = |row: usize| origin + self.top(row) + (CARD_H + HERO_EXTRA * self.hero(row)) * 0.5;
        let focus_y = lerp(center(lo), center(hi), self.focus - lo as f32)
            .clamp(view.top(), view.bottom());
        let warp = Warp {
            cx: view.center().x,
            focus_y,
            span: view.height().max(360.) * 0.95,
            k: 0.115,
        };

        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(view));
        child.set_clip_rect(view.intersect(ui.clip_rect()));
        child.style_mut().interaction.selectable_labels = false;
        let first = (((self.scroll - PAD_TOP - HERO_EXTRA) / PITCH).floor().max(0.)) as usize;
        let now = ui.input(|i| i.time);
        let since = now - *self.dealt_at.get_or_insert(now);
        let mut hero_slot = None;
        for row in first..total {
            let hero = self.hero(row);
            let order = (row - first) as f64;
            let arrive = (((since - order * STAGGER) / 0.24).clamp(0., 1.)) as f32;
            let arrive = 1. - (1. - arrive).powi(3);
            if arrive < 1. {
                ui.ctx().request_repaint();
            }
            let top = origin + self.top(row) + 22. * (1. - arrive);
            if top > view.bottom() {
                break;
            }
            let slot = Slot {
                row,
                rect: Rect::from_min_size(
                    pos2(view.left() + SIDE, top),
                    vec2(view.width() - SIDE * 2. - 6., CARD_H + HERO_EXTRA * hero),
                ),
                hero,
                selected: row == selected,
                warp,
            };
            if slot.rect.bottom() < view.top() {
                continue;
            }
            // The card nearest the viewer is painted last, over its neighbours' shadows.
            if row == selected {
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

        // Cards dissolve into the dark at the edges of the stage.
        let p = ui.painter().with_clip_rect(view);
        let shade = fade(BG_DEEP, 0.85);
        if self.scroll > 1. {
            let band = Rect::from_min_size(view.min, vec2(view.width(), 18.));
            paint_vertical_gradient(&p, band, shade, egui::Color32::TRANSPARENT);
        }
        if self.scroll < max_scroll - 1. {
            let band = Rect::from_min_max(pos2(view.left(), view.bottom() - 26.), view.max);
            paint_vertical_gradient(&p, band, egui::Color32::TRANSPARENT, shade);
        }

        if max_scroll > 0. {
            let track = Rect::from_min_max(
                pos2(view.right() - 5., view.top() + 6.),
                pos2(view.right() - 1., view.bottom() - 6.),
            );
            let len = (track.height() * view.height() / content_h).max(28.);
            let at = track.top() + (track.height() - len) * self.scroll / max_scroll;
            let grab = ui.interact(
                track.expand2(vec2(5., 0.)),
                ui.id().with("deck_scroll"),
                Sense::click_and_drag(),
            );
            if let Some(pos) = grab.interact_pointer_pos().filter(|_| grab.is_pointer_button_down_on()) {
                let t = ((pos.y - track.top() - len * 0.5) / (track.height() - len).max(1.)).clamp(0., 1.);
                self.target = t * max_scroll;
                self.scroll = self.target;
            }
            let strength = if grab.hovered() || grab.dragged() { 0.75 } else { 0.3 };
            p.rect_filled(
                Rect::from_min_size(pos2(track.left(), at), vec2(track.width(), len)),
                2.,
                fade(INK_DIM, strength),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(list: &mut FocusList, total: usize, selected: usize, reveal: bool) -> Vec<(usize, Rect)> {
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
                    list.show(ui, total, selected, reveal, |_, slot| {
                        seen.push((slot.row, slot.rect));
                    });
                });
            });
        }
        seen
    }

    #[test]
    fn only_visible_rows_are_laid_out() {
        let mut list = FocusList::default();
        let rows = run(&mut list, 5000, 0, true);
        assert!(rows.len() < 12, "{}", rows.len());
        assert!(rows.iter().any(|(row, _)| *row == 0));
    }

    #[test]
    fn selection_is_revealed_and_grows() {
        let mut list = FocusList::default();
        let rows = run(&mut list, 5000, 3200, true);
        let (_, hero) = rows.iter().find(|(row, _)| *row == 3200).expect("selected row shown");
        assert!((hero.height() - (CARD_H + HERO_EXTRA)).abs() < 0.5);
        assert!(hero.top() >= 0. && hero.bottom() <= 500.);
        let (_, other) = rows.iter().find(|(row, _)| *row == 3198).unwrap();
        assert!((other.height() - CARD_H).abs() < 0.5);
        // Rows never overlap, whatever the hero is doing.
        let mut sorted = rows.clone();
        sorted.sort_by_key(|(row, _)| *row);
        for pair in sorted.windows(2) {
            assert!(pair[0].1.bottom() <= pair[1].1.top() + 0.01);
        }
    }
}
