use std::collections::BTreeSet;

use super::button::{close_button, toggle};
use crate::geom::{Rect, Vec2};
use crate::input::Key;
use crate::layout::{self, Size};
use crate::text::{self, Align};
use crate::ui::{Id, Ui};

const INDENT: f32 = 18.0;

// `keys[g]` is the item's group under grouping g.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TreeItem {
    pub label: String,
    pub tag: String,
    pub keys: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TreeRow {
    Group {
        key: String,
        count: usize,
        open: bool,
    },
    Item(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeEvent {
    Chosen(usize),
    Closed,
}

#[derive(Clone, Debug, Default)]
pub struct SideTree {
    pub open: bool,
    pub grouping: usize,
    pub collapsed: BTreeSet<String>,
    pub scroll: usize,
    pub cursor: Option<usize>,
    pub active: Option<usize>,
    armed: bool,
}

impl SideTree {
    pub fn open(&mut self) {
        self.open = true;
        self.armed = false;
        self.cursor = None;
    }

    fn key<'a>(&self, item: &'a TreeItem) -> &'a str {
        item.keys.get(self.grouping).map_or("", String::as_str)
    }

    // Groups keep the order of their first item.
    pub fn rows(&self, items: &[TreeItem]) -> Vec<TreeRow> {
        let mut keys: Vec<&str> = Vec::new();
        for it in items {
            if !keys.contains(&self.key(it)) {
                keys.push(self.key(it));
            }
        }
        let mut out = Vec::new();
        for k in keys {
            let members: Vec<usize> = (0..items.len())
                .filter(|&i| self.key(&items[i]) == k)
                .collect();
            let open = !self.collapsed.contains(k);
            out.push(TreeRow::Group {
                key: k.to_owned(),
                count: members.len(),
                open,
            });
            if open {
                out.extend(members.into_iter().map(TreeRow::Item));
            }
        }
        out
    }

    pub fn toggle_group(&mut self, key: &str) {
        if !self.collapsed.remove(key) {
            self.collapsed.insert(key.to_owned());
        }
    }

    pub fn set_grouping(&mut self, g: usize) {
        if g != self.grouping {
            self.grouping = g;
            self.collapsed.clear();
            self.scroll = 0;
            self.cursor = None;
        }
    }

    pub fn rect(area: Rect) -> Rect {
        let w = (area.w * 0.285).clamp(456.0, 520.0).min(area.w);
        Rect::new(area.x, area.y, w, area.h).snapped()
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        title: &str,
        groupings: &[&str],
        items: &[TreeItem],
    ) -> Option<TreeEvent> {
        if !self.open {
            return None;
        }
        ui.begin_modal();
        let ev = self.run(ui, area, title, groupings, items);
        ui.end_modal();
        self.armed = true;
        if ev == Some(TreeEvent::Closed) {
            self.open = false;
        }
        ev
    }

    fn run(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        title: &str,
        groupings: &[&str],
        items: &[TreeItem],
    ) -> Option<TreeEvent> {
        let th = ui.theme.clone();
        let rect = Self::rect(area);
        let (header, rest) = rect.split_top(th.header_h);
        let side = th.button_h;
        let close_y = header.y + ((header.h - side) * 0.5).floor();
        let close = Rect::new(header.right() - th.pad - side, close_y, side, side);
        let mut body = rest.inset(th.pad);
        let by_row = (groupings.len() > 1).then(|| {
            let (r, b) = body.split_top(th.button_h);
            body = b.split_top(th.gap * 2.0).1;
            r
        });
        let list = body;
        let visible = ((list.h / th.row_h).floor() as usize).max(1);
        let input = ui.input.clone();
        let base = Id::from(title).0;
        let mut ev = None;

        let (dl, m) = ui.split();
        dl.fill_rect(rect, th.panel);
        dl.vline(rect.right() - 1.0, rect.y, rect.bottom(), 1.0, th.line);
        let title_r = Rect::new(
            header.x + th.pad,
            header.y,
            close.x - th.gap - header.x - th.pad,
            header.h,
        );
        let t = text::fit_text(m, title, th.font_title, title_r.w);
        dl.text(
            text::place(m, &t, th.font_title, title_r, Align::Start),
            &t,
            th.font_title,
            th.text,
        );
        dl.hline(
            header.x,
            header.right(),
            header.bottom() - 1.0,
            1.0,
            th.line,
        );
        if close_button(ui, base ^ 1, close).clicked {
            ev = Some(TreeEvent::Closed);
        }
        if let Some(r) = by_row {
            let cells = layout::row(r, &vec![Size::Fill(1.0); groupings.len()], th.gap);
            for (i, (c, label)) in cells.iter().zip(groupings).enumerate() {
                let mut on = self.grouping == i;
                if toggle(ui, base.wrapping_add(16 + i as u64), *c, label, &mut on).clicked {
                    self.set_grouping(i);
                }
            }
        }

        let rows = self.rows(items);
        let last = rows.len().saturating_sub(1);
        if input.pressed {
            self.cursor = None;
        }
        if input.key(Key::Down) {
            self.cursor = Some(self.cursor.map_or(0, |c| (c + 1).min(last)));
        }
        if input.key(Key::Up) {
            self.cursor = Some(self.cursor.map_or(0, |c| c.saturating_sub(1)));
        }
        if let Some(c) = self.cursor {
            let c = c.min(last);
            self.cursor = Some(c);
            self.scroll = self.scroll.min(c).max((c + 1).saturating_sub(visible));
            if input.key(Key::Enter) {
                match &rows[c] {
                    TreeRow::Group { key, .. } => self.toggle_group(key),
                    TreeRow::Item(i) => {
                        self.active = Some(*i);
                        ev = Some(TreeEvent::Chosen(*i));
                    }
                }
            }
        }
        if input.wheel != 0.0 && list.contains(input.mouse) {
            let rows_by = (input.wheel * 2.0) as i64;
            self.scroll = (self.scroll as i64 - rows_by).max(0) as usize;
        }
        self.scroll = self.scroll.min(rows.len().saturating_sub(visible));
        let outside = self.armed && input.pressed && !rect.contains(input.mouse);
        if input.key(Key::Escape) || outside {
            ev = Some(TreeEvent::Closed);
        }

        let window = rows.iter().enumerate().skip(self.scroll).take(visible);
        for (vis, (ri, row)) in window.enumerate() {
            let r = Rect::new(list.x, list.y + vis as f32 * th.row_h, list.w, th.row_h);
            let resp = ui.interact(base.wrapping_add(64 + ri as u64), r);
            let is_active = matches!(row, TreeRow::Item(i) if self.active == Some(*i));
            let bg = if is_active {
                Some(th.active)
            } else if resp.hovered || self.cursor == Some(ri) {
                Some(th.row_hover)
            } else {
                None
            };
            let (dl, m) = ui.split();
            if let Some(bg) = bg {
                dl.fill_rect(Rect::new(r.x - 4.0, r.y, r.w + 8.0, r.h), bg);
            }
            let cell = r.inset_xy(th.gap, 0.0);
            let (label, x, size, tag, fg) = match row {
                TreeRow::Group { key, count, open } => {
                    let mark = if *open { "-" } else { "+" };
                    (
                        format!("{mark} {key}"),
                        cell.x,
                        th.font,
                        count.to_string(),
                        th.text,
                    )
                }
                TreeRow::Item(i) => {
                    let it = &items[*i];
                    (
                        it.label.clone(),
                        cell.x + INDENT,
                        th.font_small,
                        it.tag.clone(),
                        th.text,
                    )
                }
            };
            let tag_w = m.width(&tag, th.font_small);
            let at = text::place(m, &tag, th.font_small, cell, Align::End);
            dl.text(at, &tag, th.font_small, th.text_dim);
            let room = cell.right() - tag_w - th.gap - x;
            let label = text::fit_text(m, &label, size, room);
            let y = text::place(m, &label, size, cell, Align::Start).y;
            dl.text(Vec2::new(x, y), &label, size, fg);
            if resp.clicked {
                match row {
                    TreeRow::Group { key, .. } => self.toggle_group(key),
                    TreeRow::Item(i) => {
                        self.active = Some(*i);
                        ev = Some(TreeEvent::Chosen(*i));
                    }
                }
            }
        }
        ev
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_group_in_first_seen_order_and_collapse() {
        let item = |a: &str, b: &str| TreeItem {
            keys: vec![a.to_owned(), b.to_owned()],
            ..TreeItem::default()
        };
        let items = [item("a", "x"), item("b", "y"), item("a", "y")];
        let g = |key: &str, count, open| TreeRow::Group {
            key: key.to_owned(),
            count,
            open,
        };
        let mut tree = SideTree::default();
        let rows = tree.rows(&items);
        let want = vec![
            g("a", 2, true),
            TreeRow::Item(0),
            TreeRow::Item(2),
            g("b", 1, true),
            TreeRow::Item(1),
        ];
        assert_eq!(rows, want);
        tree.toggle_group("a");
        assert_eq!(
            tree.rows(&items),
            vec![g("a", 2, false), g("b", 1, true), TreeRow::Item(1)]
        );
        tree.set_grouping(1);
        assert_eq!(tree.rows(&items)[2], g("y", 2, true));
    }
}
