use std::cmp::Ordering;

use super::scroll::ScrollArea;
use crate::geom::{Rect, Vec2};
use crate::text::{self, Align};
use crate::ui::{Id, Ui};

const GRIP: f32 = 8.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    pub title: String,
    pub width: f32,
    pub min: f32,
    pub resizable: bool,
}

impl Column {
    pub fn new(title: &str, width: f32) -> Self {
        Self {
            title: title.to_owned(),
            width,
            min: 60.0,
            resizable: true,
        }
    }

    pub fn fixed(title: &str, width: f32) -> Self {
        Self {
            resizable: false,
            ..Self::new(title, width)
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TableResponse {
    pub clicked: Option<usize>,
    pub sorted: bool,
}

fn cmp_cells(a: &str, b: &str) -> Ordering {
    match (a.trim().parse::<f64>(), b.trim().parse::<f64>()) {
        (Ok(x), Ok(y)) => x.total_cmp(&y),
        _ => a.to_lowercase().cmp(&b.to_lowercase()),
    }
}

// Stable row order for one column; cells that both parse as numbers compare numerically.
pub fn sort_order(rows: &[Vec<String>], col: usize, ascending: bool) -> Vec<usize> {
    let cell = |i: usize| rows[i].get(col).map_or("", String::as_str);
    let mut order: Vec<usize> = (0..rows.len()).collect();
    order.sort_by(|&a, &b| {
        let o = cmp_cells(cell(a), cell(b));
        if ascending {
            o
        } else {
            o.reverse()
        }
    });
    order
}

#[derive(Clone, Debug, Default)]
pub struct Table {
    pub columns: Vec<Column>,
    pub sort: Option<(usize, bool)>,
    pub selected: Option<usize>,
    scroll: ScrollArea,
    resizing: Option<(usize, f32, f32)>,
}

impl Table {
    pub fn new(columns: Vec<Column>) -> Self {
        Self {
            columns,
            ..Self::default()
        }
    }

    // The last column stretches to fill; widths of the others are kept.
    fn widths(&self, total: f32) -> Vec<f32> {
        let mut w: Vec<f32> = self.columns.iter().map(|c| c.width.max(c.min)).collect();
        if let Some(last) = w.last_mut() {
            let rest: f32 = self.columns[..self.columns.len() - 1]
                .iter()
                .map(|c| c.width.max(c.min))
                .sum();
            *last = last.max(total - rest);
        }
        w
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        id: impl Into<Id>,
        r: Rect,
        rows: &[Vec<String>],
    ) -> TableResponse {
        let base = id.into().0;
        let th = ui.theme.clone();
        let r = r.snapped();
        let mut out = TableResponse::default();
        let (head, body) = r.split_top(th.row_h);
        let widths = self.widths(r.w);

        let mut x = r.x;
        for (c, w) in widths.iter().enumerate() {
            let cell = Rect::new(x, head.y, *w, head.h);
            x += w;
            if self.columns[c].resizable && c + 1 < self.columns.len() {
                let grip = Rect::new(cell.right() - GRIP * 0.5, cell.y, GRIP, cell.h);
                let g = ui.interact(base.wrapping_add(200 + c as u64), grip);
                if g.pressed {
                    self.resizing = Some((c, ui.mouse().x, self.columns[c].width));
                }
                if let Some((rc, x0, w0)) = self.resizing.filter(|_| g.held) {
                    let col = &mut self.columns[rc];
                    col.width = (w0 + ui.mouse().x - x0).max(col.min);
                }
            }
            let resp = ui.interact(base.wrapping_add(1 + c as u64), cell);
            if resp.clicked {
                self.sort = match self.sort {
                    Some((sc, asc)) if sc == c => Some((c, !asc)),
                    _ => Some((c, true)),
                };
                out.sorted = true;
            }
            let (dl, m) = ui.split();
            dl.fill_rect(cell, if resp.hovered { th.hover } else { th.raised });
            dl.vline(cell.right() - 1.0, cell.y, cell.bottom(), 1.0, th.line);
            let inner = cell.inset_xy(th.gap * 1.5, 0.0);
            let title = text::fit_text(m, &self.columns[c].title, th.font_small, inner.w - 16.0);
            let at = text::place(m, &title, th.font_small, inner, Align::Start);
            dl.text(at, &title, th.font_small, th.text);
            if let Some((_, asc)) = self.sort.filter(|s| s.0 == c) {
                let p = Vec2::new(inner.right() - 6.0, cell.center().y);
                let (a, b, tip) = if asc {
                    (
                        p + Vec2::new(-6.0, 4.0),
                        p + Vec2::new(6.0, 4.0),
                        p + Vec2::new(0.0, -4.0),
                    )
                } else {
                    (
                        p + Vec2::new(-6.0, -4.0),
                        p + Vec2::new(6.0, -4.0),
                        p + Vec2::new(0.0, 4.0),
                    )
                };
                dl.tri(a, b, tip, th.accent);
            }
        }
        if !ui.input.down {
            self.resizing = None;
        }
        ui.dl
            .hline(head.x, head.right(), head.bottom() - 1.0, 1.0, th.line);

        let order = match self.sort {
            Some((c, asc)) => sort_order(rows, c, asc),
            None => (0..rows.len()).collect(),
        };
        let row_h = th.row_h;
        let view = self
            .scroll
            .begin(ui, base.wrapping_add(500), body, rows.len() as f32 * row_h);
        let first = (self.scroll.offset / row_h).floor() as usize;
        let count = (view.h / row_h).ceil() as usize + 1;
        for (vis, &ri) in order.iter().enumerate().skip(first).take(count) {
            let y = view.y - self.scroll.offset + vis as f32 * row_h;
            let row = Rect::new(view.x, y, view.w, row_h);
            let resp = ui.interact(base.wrapping_add(1000 + ri as u64), row);
            if resp.clicked {
                self.selected = Some(ri);
                out.clicked = Some(ri);
            }
            let bg = if self.selected == Some(ri) {
                Some(th.active)
            } else if resp.hovered {
                Some(th.row_hover)
            } else {
                (vis % 2 == 1).then_some(th.surface)
            };
            let (dl, m) = ui.split();
            if let Some(bg) = bg {
                dl.fill_rect(row, bg);
            }
            let mut x = view.x;
            for (c, w) in widths.iter().enumerate() {
                let cell = Rect::new(x, y, *w, row_h).inset_xy(th.gap * 1.5, 0.0);
                x += w;
                let s = rows[ri].get(c).map_or("", String::as_str);
                let align = if s.trim().parse::<f64>().is_ok() {
                    Align::End
                } else {
                    Align::Start
                };
                let s = text::fit_text(m, s, th.font_small, cell.w);
                let at = text::place(m, &s, th.font_small, cell, align);
                dl.text(at, &s, th.font_small, th.text);
            }
        }
        self.scroll.end(ui);
        ui.dl.stroke_rect(r, 1.0, th.line);
        out
    }
}
