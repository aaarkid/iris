use crate::geom::{Rect, Vec2};
use crate::input::Key;
use crate::text::{self, Align};
use crate::ui::{Id, Ui};

const PAD: f32 = 4.0;

// Rows of a popup list; Up/Down move `hot`, Enter or a click picks.
fn menu(
    ui: &mut Ui,
    base: u64,
    list: Rect,
    items: &[&str],
    hot: &mut Option<usize>,
    current: Option<usize>,
) -> Option<usize> {
    let th = ui.theme.clone();
    let last = items.len().saturating_sub(1);
    if ui.input.key(Key::Down) {
        *hot = Some(hot.map_or(0, |h| (h + 1).min(last)));
    }
    if ui.input.key(Key::Up) {
        *hot = Some(hot.map_or(last, |h| h.saturating_sub(1)));
    }
    let mut picked = hot.filter(|_| ui.input.key(Key::Enter));
    ui.dl.fill_rect(list, th.panel);
    for (i, item) in items.iter().enumerate() {
        let r = Rect::new(
            list.x + PAD,
            list.y + PAD + i as f32 * th.row_h,
            list.w - 2.0 * PAD,
            th.row_h,
        );
        let resp = ui.interact(base.wrapping_add(8 + i as u64), r);
        if resp.hovered && ui.mouse_delta() != Vec2::ZERO {
            *hot = Some(i);
        }
        if resp.clicked {
            picked = Some(i);
        }
        let bg = if *hot == Some(i) {
            Some(th.row_hover)
        } else {
            (current == Some(i)).then_some(th.raised)
        };
        let (dl, m) = ui.split();
        if let Some(bg) = bg {
            dl.fill_rect(r, bg);
        }
        let cell = r.inset_xy(th.button_pad_x, 0.0);
        let label = text::fit_text(m, item, th.font_small, cell.w);
        let at = text::place(m, &label, th.font_small, cell, Align::Start);
        let fg = if current == Some(i) {
            th.accent
        } else {
            th.text
        };
        dl.text(at, &label, th.font_small, fg);
    }
    ui.dl.stroke_rect(list, 1.0, th.line);
    picked
}

fn list_height(ui: &Ui, n: usize) -> f32 {
    n as f32 * ui.theme.row_h + 2.0 * PAD
}

#[derive(Clone, Debug, Default)]
pub struct Dropdown {
    pub open: bool,
    hot: Option<usize>,
    armed: bool,
}

impl Dropdown {
    // Returns true when the selection changed.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        id: impl Into<Id>,
        r: Rect,
        options: &[&str],
        selected: &mut usize,
    ) -> bool {
        let base = id.into().0;
        let th = ui.theme.clone();
        let before = *selected;
        let resp = ui.interact(base, r);
        if resp.clicked && !self.open {
            self.open = true;
            self.armed = false;
            self.hot = Some(*selected);
        } else if resp.clicked {
            self.open = false;
        }
        let bg = if self.open || resp.hovered {
            th.hover
        } else {
            th.raised
        };
        let (dl, m) = ui.split();
        dl.fill_rect(r, bg);
        dl.stroke_rect(r, 1.0, th.line);
        let arrow = 7.0;
        let cell = Rect::new(
            r.x + th.button_pad_x,
            r.y,
            r.w - 2.0 * th.button_pad_x - 2.0 * arrow - th.gap,
            r.h,
        );
        let label = options.get(*selected).copied().unwrap_or("");
        let label = text::fit_text(m, label, th.font_small, cell.w);
        let at = text::place(m, &label, th.font_small, cell, Align::Start);
        dl.text(at, &label, th.font_small, th.text);
        let c = Vec2::new(r.right() - th.button_pad_x - arrow, r.center().y);
        let (a, b, tip) = if self.open {
            (
                c + Vec2::new(-arrow, 3.0),
                c + Vec2::new(arrow, 3.0),
                c + Vec2::new(0.0, -4.0),
            )
        } else {
            (
                c + Vec2::new(-arrow, -3.0),
                c + Vec2::new(arrow, -3.0),
                c + Vec2::new(0.0, 4.0),
            )
        };
        dl.tri(a, b, tip, th.text_dim);
        ui.focus_ring(&resp, r);

        if self.open {
            let h = list_height(ui, options.len());
            let below = r.bottom() + 2.0 + h <= ui.input.screen.y || ui.input.screen.y <= 0.0;
            let y = if below {
                r.bottom() + 2.0
            } else {
                r.y - 2.0 - h
            };
            let list = Rect::new(r.x, y, r.w, h);
            ui.begin_popup(list);
            if let Some(i) = menu(ui, base, list, options, &mut self.hot, Some(*selected)) {
                *selected = i;
                self.open = false;
            }
            ui.end_popup();
            let outside = self.armed
                && ui.input.pressed
                && !list.contains(ui.mouse())
                && !r.contains(ui.mouse());
            if outside || ui.input.key(Key::Escape) {
                self.open = false;
            }
            self.armed = true;
        }
        *selected != before
    }
}

#[derive(Clone, Debug, Default)]
pub struct ContextMenu {
    pub open: bool,
    at: Vec2,
    hot: Option<usize>,
    armed: bool,
}

impl ContextMenu {
    // Opens at the pointer on a right-click inside `region`; returns the picked item.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        id: impl Into<Id>,
        region: Rect,
        items: &[&str],
    ) -> Option<usize> {
        let base = id.into().0;
        if ui.input.right_pressed && ui.hovered(region) {
            self.open = true;
            self.at = ui.mouse();
            self.hot = None;
            self.armed = false;
        }
        if !self.open {
            return None;
        }
        let th = ui.theme.clone();
        let widest = items
            .iter()
            .map(|s| ui.measure().width(s, th.font_small))
            .fold(0.0f32, f32::max);
        let w = (widest + 2.0 * th.button_pad_x + 2.0 * PAD)
            .max(200.0)
            .ceil();
        let h = list_height(ui, items.len());
        let screen = ui.input.screen;
        let x = if screen.x > 0.0 {
            self.at.x.min(screen.x - w - 4.0).max(4.0)
        } else {
            self.at.x
        };
        let y = if screen.y > 0.0 {
            self.at.y.min(screen.y - h - 4.0).max(4.0)
        } else {
            self.at.y
        };
        let list = Rect::new(x, y, w, h).snapped();
        ui.begin_popup(list);
        let picked = menu(ui, base, list, items, &mut self.hot, None);
        ui.end_popup();
        let press = ui.input.pressed || ui.input.right_pressed;
        let outside = self.armed && press && !list.contains(ui.mouse());
        if picked.is_some() || outside || ui.input.key(Key::Escape) {
            self.open = false;
        }
        self.armed = true;
        picked
    }
}
